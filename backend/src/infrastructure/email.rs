//! SMTP implementation of `EmailSender`, built on `lettre`.
//!
//! Development sends to Mailpit over plain SMTP (P6). A real provider gets
//! TLS and a username and password (P74); `Config` refuses to start with
//! plain SMTP outside development, because the email holds a reset link.

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use anyhow::Context;
use lettre::message::Mailbox;
use lettre::message::header::ContentType;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

use crate::config::{SmtpCredentials, SmtpTls};
use crate::modules::auth::application::ports::{EmailSender, OutgoingEmail, SendEmailError};

/// Upper bound for each TCP connection attempt; lettre applies it to nothing else.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Upper bound for one whole send (DNS, TLS, sign-in, message), so a stuck
/// server cannot pile up tasks.
const SEND_TIMEOUT: Duration = Duration::from_secs(30);

pub struct SmtpEmailSender {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
    /// `SEND_TIMEOUT`; a field only so tests can shorten it.
    send_timeout: Duration,
}

/// Where and how to send email, from `Config`.
pub struct SmtpSettings<'a> {
    pub host: &'a str,
    pub port: u16,
    /// A mailbox such as `dateNaow <no-reply@datenaow.local>`.
    pub from: &'a str,
    pub tls: SmtpTls,
    pub credentials: Option<&'a SmtpCredentials>,
}

impl SmtpEmailSender {
    pub fn new(settings: SmtpSettings<'_>) -> anyhow::Result<Self> {
        let from = settings
            .from
            .parse::<Mailbox>()
            .context("SMTP_FROM must be a mailbox such as `Name <user@example.com>`")?;
        let builder = match settings.tls {
            SmtpTls::None => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(settings.host),
            // `Tls::Required`: fails when the server does not offer STARTTLS.
            SmtpTls::StartTls => {
                AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(settings.host)
                    .context("failed to set up TLS for SMTP")?
            }
            SmtpTls::Implicit => AsyncSmtpTransport::<Tokio1Executor>::relay(settings.host)
                .context("failed to set up TLS for SMTP")?,
        };
        let mut builder = builder.port(settings.port).timeout(Some(CONNECT_TIMEOUT));
        if let Some(SmtpCredentials { username, password }) = settings.credentials {
            builder = builder.credentials(Credentials::new(username.clone(), password.clone()));
        }
        let transport = builder.build();
        Ok(Self {
            transport,
            from,
            send_timeout: SEND_TIMEOUT,
        })
    }

    fn message(&self, email: OutgoingEmail) -> Result<Message, SendEmailError> {
        let to = email
            .to
            .as_str()
            .parse::<Mailbox>()
            .map_err(|_| SendEmailError::InvalidAddress)?;
        Message::builder()
            .from(self.from.clone())
            .to(to)
            .subject(email.subject)
            .header(ContentType::TEXT_PLAIN)
            .body(email.text_body)
            .map_err(|_| SendEmailError::Build)
    }
}

impl EmailSender for SmtpEmailSender {
    fn send(
        &self,
        email: OutgoingEmail,
    ) -> Pin<Box<dyn Future<Output = Result<(), SendEmailError>> + Send + '_>> {
        Box::pin(async move {
            let message = self.message(email)?;
            tokio::time::timeout(self.send_timeout, self.transport.send(message))
                .await
                .map_err(|_| SendEmailError::Delivery("timeout"))?
                .map(|_| ())
                .map_err(|e| SendEmailError::Delivery(failure_kind(&e)))
        })
    }
}

/// A coarse label for a transport error. The error itself is not kept: its
/// text can include the SMTP server's reply, which may echo the address.
fn failure_kind(error: &lettre::transport::smtp::Error) -> &'static str {
    if error.is_timeout() {
        "timeout"
    } else if error.is_transient() {
        "transient SMTP reply"
    } else if error.is_permanent() {
        "permanent SMTP reply"
    } else {
        "connection or protocol error"
    }
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;
    use tokio::task::JoinHandle;

    use super::*;
    use crate::modules::users::domain::Email;

    fn email() -> OutgoingEmail {
        OutgoingEmail {
            to: Email::parse("an@example.com").unwrap(),
            subject: "Đặt lại mật khẩu dateNaow".to_owned(),
            text_body: "Xin chào".to_owned(),
        }
    }

    const FROM: &str = "dateNaow <no-reply@datenaow.local>";

    fn settings(port: u16, tls: SmtpTls) -> SmtpSettings<'static> {
        SmtpSettings {
            host: "localhost",
            port,
            from: FROM,
            tls,
            credentials: None,
        }
    }

    /// An SMTP server without `STARTTLS` that gladly takes everything in
    /// plain text, so a client that fell back would be caught. Serves one
    /// connection and returns every byte the client sent.
    async fn plain_smtp_server() -> (u16, JoinHandle<Vec<u8>>) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let (reader, mut writer) = stream.into_split();
            let mut reader = BufReader::new(reader);
            let mut received = Vec::new();
            let mut in_data = false;
            // Write errors only mean that the client has left.
            let _ = writer.write_all(b"220 fake ESMTP\r\n").await;
            loop {
                let start = received.len();
                // 0 or an error: the client closed the connection.
                if !matches!(reader.read_until(b'\n', &mut received).await, Ok(n) if n > 0) {
                    return received;
                }
                let line = String::from_utf8_lossy(&received[start..]).to_ascii_uppercase();
                let reply: &[u8] = if in_data {
                    if line != ".\r\n" {
                        continue;
                    }
                    in_data = false;
                    b"250 queued\r\n"
                } else if line.starts_with("EHLO") {
                    b"250-fake\r\n250 AUTH PLAIN LOGIN\r\n"
                } else if line.starts_with("AUTH") {
                    b"235 accepted\r\n"
                } else if line.starts_with("DATA") {
                    in_data = true;
                    b"354 go ahead\r\n"
                } else {
                    b"250 ok\r\n"
                };
                let _ = writer.write_all(reply).await;
            }
        });
        (port, server)
    }

    /// Sends `email()` with a username and password to a plain-text server.
    /// Returns the result and what the server received.
    async fn send_to_plain_server(tls: SmtpTls) -> (Result<(), SendEmailError>, Vec<u8>) {
        let (port, server) = plain_smtp_server().await;
        let credentials = SmtpCredentials {
            username: "mailer".to_owned(),
            password: "canary-password".to_owned(),
        };
        let sender = SmtpEmailSender::new(SmtpSettings {
            host: "127.0.0.1",
            credentials: Some(&credentials),
            ..settings(port, tls)
        })
        .unwrap();
        let result = sender.send(email()).await;
        drop(sender);
        let received = tokio::time::timeout(Duration::from_secs(5), server)
            .await
            .expect("the client should have closed the connection")
            .unwrap();
        (result, received)
    }

    /// The commands and content that must never travel in plain text.
    fn sensitive_parts(received: &[u8]) -> Vec<&'static str> {
        let text = String::from_utf8_lossy(received).to_ascii_uppercase();
        [
            "AUTH",
            "MAIL FROM",
            "RCPT TO",
            "DATA",
            "SUBJECT:",
            "AN@EXAMPLE.COM",
        ]
        .into_iter()
        .filter(|part| text.contains(part))
        .collect()
    }

    /// Shows that the fake server would notice plain-text mail, so the two
    /// tests below cannot pass by accident.
    #[tokio::test]
    async fn plain_smtp_signs_in_and_delivers() {
        let (result, received) = send_to_plain_server(SmtpTls::None).await;
        assert_eq!(result, Ok(()));
        assert_eq!(
            sensitive_parts(&received),
            [
                "AUTH",
                "MAIL FROM",
                "RCPT TO",
                "DATA",
                "SUBJECT:",
                "AN@EXAMPLE.COM"
            ]
        );
    }

    #[tokio::test]
    async fn starttls_never_falls_back_to_plain_text() {
        let (result, received) = send_to_plain_server(SmtpTls::StartTls).await;
        assert!(
            matches!(result, Err(SendEmailError::Delivery(_))),
            "{result:?}"
        );
        // The client did get as far as learning that STARTTLS is missing.
        assert!(received.starts_with(b"EHLO"), "{received:?}");
        assert!(
            sensitive_parts(&received).is_empty(),
            "{:?}",
            sensitive_parts(&received)
        );
    }

    #[tokio::test]
    async fn implicit_tls_starts_with_a_tls_handshake() {
        let (result, received) = send_to_plain_server(SmtpTls::Implicit).await;
        assert!(
            matches!(result, Err(SendEmailError::Delivery(_))),
            "{result:?}"
        );
        // 0x16: the TLS record type of a ClientHello.
        assert_eq!(received.first(), Some(&0x16), "{received:?}");
        assert!(
            sensitive_parts(&received).is_empty(),
            "{:?}",
            sensitive_parts(&received)
        );
    }

    /// As with `starttls` on a port that expects TLS first: both sides wait.
    #[tokio::test]
    async fn silent_server_times_out() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut sender = SmtpEmailSender::new(SmtpSettings {
            host: "127.0.0.1",
            ..settings(port, SmtpTls::StartTls)
        })
        .unwrap();
        sender.send_timeout = Duration::from_millis(100);

        let result = tokio::time::timeout(Duration::from_secs(5), sender.send(email()))
            .await
            .expect("the send should give up by itself");
        assert_eq!(result, Err(SendEmailError::Delivery("timeout")));
    }

    #[test]
    fn new_rejects_invalid_from() {
        for tls in [SmtpTls::None, SmtpTls::StartTls, SmtpTls::Implicit] {
            assert!(
                SmtpEmailSender::new(SmtpSettings {
                    from: "not a mailbox",
                    ..settings(1025, tls)
                })
                .is_err()
            );
            assert!(SmtpEmailSender::new(settings(1025, tls)).is_ok());
        }
    }

    #[test]
    fn message_has_sender_recipient_subject_and_plain_text_body() {
        let sender = SmtpEmailSender::new(settings(1025, SmtpTls::None)).unwrap();
        let formatted = String::from_utf8(sender.message(email()).unwrap().formatted()).unwrap();
        assert!(
            formatted.contains("From: dateNaow <no-reply@datenaow.local>"),
            "{formatted}"
        );
        assert!(formatted.contains("To: an@example.com"), "{formatted}");
        assert!(
            formatted.contains("Content-Type: text/plain; charset=utf-8"),
            "{formatted}"
        );
        // The Vietnamese subject is RFC 2047 encoded.
        assert!(formatted.contains("Subject: =?utf-8?"), "{formatted}");
    }
}
