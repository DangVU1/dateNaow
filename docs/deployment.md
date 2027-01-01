# Deploying and operating dateNaow

For one person who runs the app on one Ubuntu server, and who has not done this before.
Do sections 1 to 5 in order the first time. Later, use sections 5 to 8 when you need them.

| | |
|---|---|
| Where things live | the clone in `/opt/datenaow`; settings in `deploy/.env` and `deploy/.env.backup`; data in Docker volumes named `datenaow-prod_…` |
| How a version gets there | GitHub Actions builds and tests two images for every merge into `main`; `deploy/deploy.sh` on the server downloads and starts them |
| How data is saved | every night `deploy/backup.sh` sends an encrypted copy to Backblaze B2 |

**How to read the commands**

- "On your computer" means PowerShell on Windows. Everything else runs on the server, in bash.
- Replace these examples with your own values: `app.example.com` (the address of the app,
  called `APP_DOMAIN`), `example.com` (your domain), `203.0.113.10` (the server's address),
  `deploy` (your user on the server), `datenaow-backup-example` (the B2 bucket).
- `<...>` stands for something you type yourself: replace it **including** the `<` and `>`.
- Variables such as `COMMIT=…` and the shortcut `restic()` last only in the window where you
  typed them.
- The repository is public. Never commit the real values, and never paste a secret into a
  chat, an issue or a screenshot.
- **Stop when a result differs from "Expect".** Do not go on to the next step.
- **DANGER** marks what cannot be undone, or can lock you out. Read the box before you type.

**What has been tried** (2027-01-01). Steps marked **(untested)** have not been run for real:
there was no server, domain, Resend or B2 account yet. They follow the official documentation
linked next to them. The other commands for the server in sections 3 to 7 were run in an Ubuntu
24.04 container with the published images, a local backup repository and a `localhost`
certificate. Nobody has walked through the whole guide on a real server yet.

**Words used here.** *Migration*: a change of the database's structure that comes with a new
version. *restic*: the program that encrypts and stores the backups. *Snapshot*: one backup.
*Unit*: a job or timer of systemd, the part of Ubuntu that starts programs. *Implicit TLS*: a
connection that is encrypted from the first byte.

---

## Before the first real user

- [ ] **First of all, before you rent or install anything: a lawyer has answered the questions in
  [`DECISIONS.md`](DECISIONS.md) #80.** Two filings may be due 60 days after the first real user.
  One question is about moving personal data abroad; a foreign server, B2 and Resend may all
  count, so the answer can decide where the server stands.
- [ ] **Only a few acquaintances, told how their data is handled** (#69). The app has no
  privacy policy, consent step or account deletion until plan 6 is done. Do not open it up
  before that.
- [ ] Every check in [5.3](#53-checks-before-you-invite-anyone) has passed.

Nothing in the app enforces this: **anyone who knows the address can sign up.** The address is
not a secret either, because every HTTPS certificate is listed in public logs.

---

## 1. What you need

Each purchase is your own decision; prices are in plan 5, "Chi phí".

| What | Requirements |
|---|---|
| Server (VPS) | **Ubuntu 24.04 LTS, x86-64** (also called amd64 or Intel/AMD; the images do not run on ARM). 2 vCPU and 2 GB RAM should do; this was not measured. A public IPv4 address. A **web console** in the provider's panel, your way back in when SSH fails. |
| Domain | One you can edit the DNS records of. |
| [Resend](https://resend.com) account | Sends the password-reset emails. Free: 100 emails a day. |
| [Backblaze B2](https://www.backblaze.com/cloud-storage) account | Keeps the backups. Free: 10 GB. |
| Password manager | Holds a copy of every secret, **outside the server**. |
| Docker Desktop on your computer | Runs the B2 tool in 4.3. |

Leave the provider's own automatic server backups or snapshots **off**, or make sure they are
deleted within 30 days. They are not encrypted with your key, and they would keep data that
users deleted longer than the 30 days the app promises (#81).

---

## 2. DNS

### 2.1 The address of the app

At your DNS provider create one record:

| Type | Name | Value |
|---|---|---|
| `A` | `app` (for `app.example.com`) | the server's IPv4 address |

- **No `AAAA` record.** All IPv6 visitors would look like one person, and one of them could
  lock out the others at sign-in.
- On Cloudflare choose **DNS only** (grey cloud), not "Proxied", for the same reason.

Check on your computer:

```powershell
Resolve-DnsName app.example.com -Type A
Resolve-DnsName app.example.com -Type AAAA
```

Expect: the first shows your server's address. The second shows no `AAAA` line with an address
(an `SOA` line is fine). A new record can take from minutes to hours.

### 2.2 Email records (untested)

1. In Resend: **Domains**, add `example.com`. Turn click and open tracking **off**: it would
   rewrite the reset links ([docs](https://resend.com/docs/dashboard/domains/introduction)).
2. Copy **every** record it shows into your DNS, exactly. They prove that Resend may send for
   your domain (SPF and DKIM). Depending on the domain they are `TXT` and `MX`, or `CNAME`
   ([docs](https://resend.com/docs/knowledge-base/what-if-my-domain-is-not-verifying)). On
   Cloudflare, these are also "DNS only".
3. Add the DMARC record, if the domain has none yet
   ([docs](https://resend.com/docs/dashboard/domains/dmarc)): type `TXT`, name `_dmarc`, value
   `v=DMARC1; p=none;`

Expect: Resend shows the domain as **Verified**. This often takes 15 minutes, at most 72 hours.

---

## 3. The server

Tried in a container, except for the first login, swap and the full Docker installation
**(untested)**.

### 3.1 Your own user, with a key

On your computer, unless you already have a key:

```powershell
ssh-keygen -t ed25519
```

Accept the suggested file and choose a passphrase. If it asks `Overwrite (y/n)?`, answer `n`: you
already have a key, use that one. The command makes `id_ed25519` (private: never
leaves your computer) and `id_ed25519.pub` (public: goes to servers).

Log in with what the provider gave you, usually `ssh root@203.0.113.10`. The first time it asks
`Are you sure you want to continue connecting`: type `yes`. If you were given another name than
`root`, for example `ubuntu`, run `sudo -i` after logging in. Create your user:

```bash
adduser deploy               # choose a strong password and put it in the password manager
usermod -aG sudo deploy
```

On your computer, send the public key (it asks for the password you just chose):

```powershell
Get-Content $env:USERPROFILE\.ssh\id_ed25519.pub | ssh deploy@203.0.113.10 "umask 077; mkdir -p ~/.ssh; tr -d '\r' >> ~/.ssh/authorized_keys"
```

If it answers `Permission denied (publickey)`, the server already refuses passwords. Then
install the key from the root session: run `mkdir -p /home/deploy/.ssh`, put the one line of
`id_ed25519.pub` into `/home/deploy/.ssh/authorized_keys` with `nano`, and run
`chown -R deploy: /home/deploy/.ssh && chmod 700 /home/deploy/.ssh && chmod 600 /home/deploy/.ssh/authorized_keys`.

### 3.2 Turn off password sign-in

> **DANGER: you can lock yourself out here.** Keep the root window open until the end of 3.2. First
> prove, in a **second** window, that the key works:
>
> ```powershell
> ssh -o PasswordAuthentication=no -o KbdInteractiveAuthentication=no deploy@203.0.113.10
> ```
>
> Expect: it asks at most for the **key's** passphrase, and you are in. Then `sudo whoami`
> there must print `root`. If either fails, do not go on. Also open the provider's web console
> once, so you know that it works.

In the second window:

```bash
sudo tee /etc/ssh/sshd_config.d/00-datenaow.conf > /dev/null <<'EOF'
PasswordAuthentication no
KbdInteractiveAuthentication no
PermitRootLogin no
EOF
sudo sshd -t && sudo systemctl restart ssh
sudo sshd -T | grep -E '^(passwordauthentication|kbdinteractiveauthentication|permitrootlogin)'
```

Expect: three lines, all ending in `no`. (SSH uses the first value it finds, so the file name
starts with `00` to come before the provider's own file.)

Open a **third** window and log in again. Only when that works, close the others.
Locked out? Open the provider's web console, sign in as `deploy` with the password, and run
`sudo rm /etc/ssh/sshd_config.d/00-datenaow.conf && sudo systemctl restart ssh`.

From here on you are always `deploy`.

### 3.3 Firewall, updates, swap

Allow SSH **before** turning the firewall on, or you lock yourself out:

```bash
sudo ufw allow OpenSSH
sudo ufw allow 80/tcp
sudo ufw allow 443/tcp
sudo ufw enable                 # answer y
sudo ufw status
```

Expect: `Status: active`, and the three rules (again with `(v6)`).

> **Docker ignores this firewall.** A port that Docker publishes is open to the Internet
> whatever `ufw` says ([docs](https://docs.docker.com/engine/install/ubuntu/#firewall-limitations)).
> In `deploy/docker-compose.yml` only `web` may have `ports:`. Never add it to `postgres` or
> `backend`. If the provider has a firewall of its own, allow TCP 22, 80 and 443 there too.

Updates:

```bash
sudo apt update && sudo apt upgrade -y
sudo apt install -y unattended-upgrades git curl openssl nano
cat /etc/apt/apt.conf.d/20auto-upgrades
swapon --show
```

Expect: `20auto-upgrades` has two lines ending in `"1";`. Security updates now install themselves;
restarting for them is your job (section 8).

Swap is disk space used when memory runs out. **If `swapon --show` printed something, the server
already has it: skip this block.** Otherwise make 2 GB:

```bash
sudo fallocate -l 2G /swapfile
sudo chmod 600 /swapfile
sudo mkswap /swapfile
sudo swapon /swapfile
echo '/swapfile none swap sw 0 0' | sudo tee -a /etc/fstab
swapon --show
```

Expect: the last command lists `/swapfile` with 2G.

### 3.4 Docker

From Docker's own source ([docs](https://docs.docker.com/engine/install/ubuntu/)):

```bash
sudo install -m 0755 -d /etc/apt/keyrings
sudo curl -fsSL https://download.docker.com/linux/ubuntu/gpg -o /etc/apt/keyrings/docker.asc
sudo chmod a+r /etc/apt/keyrings/docker.asc
sudo tee /etc/apt/sources.list.d/docker.sources > /dev/null <<EOF
Types: deb
URIs: https://download.docker.com/linux/ubuntu
Suites: $(. /etc/os-release && echo "${UBUNTU_CODENAME:-$VERSION_CODENAME}")
Components: stable
Architectures: $(dpkg --print-architecture)
Signed-By: /etc/apt/keyrings/docker.asc
EOF
sudo apt update
sudo apt install -y docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin
sudo usermod -aG docker deploy
exit
```

Log in again (the new group only counts from the next login), then:

```bash
docker run --rm hello-world
docker compose version
uname -m
```

Expect: `Hello from Docker!`, a version number, and `x86_64`.

Members of the `docker` group can do anything on the server, like root. Add nobody else.

---

## 4. Installation

### 4.1 The code

```bash
sudo mkdir /opt/datenaow
sudo chown deploy: /opt/datenaow
git clone https://github.com/DangVU1/dateNaow.git /opt/datenaow
ls /opt/datenaow/deploy
```

Expect: `backup.sh  deploy.sh  docker-compose.yml  restore-drill.sh  smoke.sh  systemd`. The
backup timer needs exactly this path. Do not edit files in the clone: `deploy.sh` refuses to
run when something changed (the two `.env` files are ignored by Git and do not count).

### 4.2 `deploy/.env`: settings of the app

> **DANGER: run this block only once.** Later it would replace your secrets, and the app could
> no longer open its database. To change a value, use only `nano .env`. If the file got lost,
> restore it from the password manager.

```bash
cd /opt/datenaow/deploy
ls .env                      # expect: No such file or directory. Otherwise STOP.
```

```bash
install -m 600 .env.example .env
for key in POSTGRES_PASSWORD JWT_SECRET KEYWORD_USER_SECRET; do
  sed -i "s/^$key=\$/$key=$(openssl rand -hex 32)/" .env
done
nano .env
```

The loop has filled the three secrets. In `nano` fill in the rest, then save with `Ctrl+O`,
`Enter`, and leave with `Ctrl+X`:

| Variable | Value |
|---|---|
| `APP_DOMAIN` | `app.example.com`: no `https://`, no `/` |
| `IMAGE_TAG` | leave empty, `deploy.sh` writes it |
| `SMTP_HOST` | `smtp.resend.com` |
| `SMTP_PORT` | `465` |
| `SMTP_TLS` | `implicit` |
| `SMTP_USERNAME` | `resend` |
| `SMTP_PASSWORD` | a Resend API key: permission **Sending access**, limited to your domain |
| `SMTP_FROM` | `'dateNaow <no-reply@example.com>'`, with the quotes; the domain is the one verified in 2.2 |

Leave the commented lines at the end as they are. Check:

```bash
IMAGE_TAG=check docker compose config --quiet && echo "settings complete"
stat -c '%a %n' .env
grep -cE '^(POSTGRES_PASSWORD|JWT_SECRET|KEYWORD_USER_SECRET)=[0-9a-f]{64}$' .env
timeout 10 openssl s_client -connect smtp.resend.com:465 -brief < /dev/null
```

Expect: `settings complete`; `600 .env`; `3`; and `CONNECTION ESTABLISHED` with
`Verification: OK`. An error `required variable … is missing a value` names what is still
empty. If the last command hangs, the provider blocks port 465: try `2465` in both places (also
implicit TLS), or ask the provider to open it.

Now copy the whole content of `.env` (`cat .env`) into the password manager. **Do it again
after every change.** Clear the screen with `clear`.

### 4.3 The bucket and its key (untested)

1. In B2: **Buckets**, **Create a Bucket**. Choose **Private**. Object Lock stays off. Note the
   **Endpoint**, for example `s3.us-west-004.backblazeb2.com`.
2. In the bucket's **Lifecycle Settings** choose **Keep prior versions for this number of
   days**, and enter **7**.

   restic only *hides* old files at B2. This rule deletes hidden files for good after 7 days.
   Without it, deleted data would stay there forever; and for those 7 days you can undo a
   deletion ([6.4](#64-backups-were-deleted-get-them-back-from-b2)).
3. Create the server's key with the B2 command-line tool, because the website does not say
   whether its "Read and Write" key can delete for good.

On your computer, with Docker Desktop running, sign the tool in. It asks for the ID and the value
of your **master** application key (B2 website, **Application Keys**). That key stays on your
computer: never put it on the server.

```powershell
docker run --rm -it -v b2-cli:/root backblazeit/b2:5.0.4 b2v5 account authorize
```

When that is done, one line at a time:

```powershell
docker run --rm -v b2-cli:/root backblazeit/b2:5.0.4 b2v5 bucket get datenaow-backup-example
docker run --rm -v b2-cli:/root backblazeit/b2:5.0.4 b2v5 key create --bucket datenaow-backup-example datenaow-server "listBuckets,listAllBucketNames,listFiles,readFiles,writeFiles"
docker run --rm -v b2-cli:/root backblazeit/b2:5.0.4 b2v5 key list --long
```

Expect:

- `bucket get` shows `"bucketType": "allPrivate"`, and one lifecycle rule with
  `"daysFromHidingToDeleting": 7` and `"daysFromUploadingToHiding": null`.
- `key create` prints the key ID and then the key. The key is shown **only once**: save both in
  the password manager now.
- `key list` shows `datenaow-server` with your bucket and the five capabilities, **without
  `deleteFiles`**. Someone who breaks into the server can then hide the backups, but not
  destroy them before the 7 days are over.

When all of that is right, make the tool forget the master key:

```powershell
docker volume rm b2-cli
```

### 4.4 `deploy/.env.backup`: settings of the backup

> **DANGER: run this block only once**, like the one for `.env`. Later it would replace
> `RESTIC_PASSWORD`, and without the old one your backups cannot be opened. To change a value, use
> only `nano .env.backup`.

```bash
cd /opt/datenaow/deploy
ls .env.backup               # expect: No such file or directory. Otherwise STOP.
```

```bash
install -m 600 /dev/null .env.backup
cat > .env.backup <<EOF
RESTIC_REPOSITORY=s3:s3.us-west-004.backblazeb2.com/datenaow-backup-example/datenaow
RESTIC_PASSWORD=$(openssl rand -hex 32)
AWS_ACCESS_KEY_ID=
AWS_SECRET_ACCESS_KEY=
EOF
nano .env.backup
```

Put in your endpoint and bucket, the key ID as `AWS_ACCESS_KEY_ID`, and the key as
`AWS_SECRET_ACCESS_KEY`. **No quotes in this file**, unlike in `.env`: they would become part of
the value.

> **DANGER: without `RESTIC_PASSWORD` every backup is lost for good.** Nobody can recover it: not
> you, not B2. When the server dies, its copy dies too. Save the whole file in the password
> manager **now**, then check that copy: run the line below, paste the password **from the
> password manager**, press `Enter` (nothing is shown while you paste).
>
> ```bash
> read -rs P; [[ $P == "$(sed -n 's/^RESTIC_PASSWORD=//p' /opt/datenaow/deploy/.env.backup)" ]] && echo same || echo DIFFERENT; unset P
> ```
>
> Expect: `same`.

Create the backup repository, then prove that this key can do what the backup needs:

```bash
restic() { docker run --rm --env-file /opt/datenaow/deploy/.env.backup --hostname datenaow restic/restic:0.20.0 "$@"; }
restic init
restic backup /etc/alpine-release --tag keytest
restic forget --tag keytest --unsafe-allow-remove-all --prune
restic snapshots
restic list locks --no-lock
```

(The first line is a shortcut that lasts until you log out; later sections use it again.)

Expect: `created restic repository …`; `snapshot … saved`; a list ending in `done`, without any
`AccessDenied` or `Fatal`; and nothing from the last two commands. On the B2 website, **Browse
Files** now shows hidden files in the bucket.

> **Not proven yet.** That B2 lets a key without `deleteFiles` hide files follows from its
> documentation, but nobody here has seen it work. If `forget` fails, **stop**. Do not add
> `deleteFiles` yourself: that gives up the protection, so it is a new decision (#71).

An error about the region: add the line `AWS_DEFAULT_REGION=us-west-004` (from your endpoint)
to `.env.backup`.

The timer comes after the first deployment, in 5.2: a backup fails as long as there is no app.

---

## 5. Deploying

### 5.1 Deploy a version

**Which commit?** Only merges into `main`, and only once GitHub Actions has finished with all
jobs green, including `publish`: that job uploads the images. Use `7060f77` or something newer:
images exist from `f001a5c` on, but that one commit has no `backup.sh` yet, so it cannot be
deployed over existing data. The images can be downloaded without signing in. See
<https://github.com/DangVU1/dateNaow/actions>, or ask on the server:

```bash
cd /opt/datenaow
git fetch origin
git log --first-parent --format='%H %cs %s' -5 origin/main
COMMIT=<the full 40 characters from the list>
for name in backend web; do
  docker manifest inspect "ghcr.io/dangvu1/datenaow-$name:$COMMIT" > /dev/null && echo "$name ready"
done
```

Expect: `backend ready` and `web ready`. `manifest unknown` means that `publish` has not
finished, or failed: wait, or look at the run. Never use "Re-run all jobs" on a commit that is
already deployed: it replaces its images.

**Deploy**, in the same window (`COMMIT` must still be set):

```bash
git checkout --detach "$COMMIT" && ./deploy/deploy.sh
echo "exit code $?"
```

Expect: after a minute or so

```text
{"status":"ok","database":"ok"}
deployed <commit> (previous good version: <commit, or none>)
exit code 0
```

Write down the previous good version: you need it to go back. The app is away for a few seconds
while the containers are replaced.

What the script does: check the commit against the database, download the images, **make a
backup** (not on the very first run, when the database is empty), start the new version, and
call the app at its public address. So **from the second deployment on it needs
`.env.backup` and the repository from 4.4**; without them it stops before changing the app.

**Exit code 4** means that the new version changes the database. Afterwards the old version can
no longer run, see [5.5](#55-going-back). To go on:

```bash
./deploy/deploy.sh --with-migrations
```

**First deployment:** the script may wait up to several minutes for the certificate, with errors
of `curl` in between. Do not interrupt it. If the address still does not answer (exit code 1),
look at `docker compose logs web` in `deploy/`. Usually the DNS record is not visible yet, or a
firewall at the provider blocks port 80 or 443. Fix that first, then run `deploy.sh` again: the
certificate authority limits failed attempts.

### 5.2 After the first deployment

**Backups every night.** Copy the units, start one backup by hand, and test it:

```bash
sudo cp /opt/datenaow/deploy/systemd/datenaow-backup.* /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now datenaow-backup.timer
sudo systemctl start datenaow-backup.service       # waits until it is done
sudo journalctl -u datenaow-backup.service -n 30 --no-pager
systemctl list-timers datenaow-backup.timer
/opt/datenaow/deploy/restore-drill.sh
```

Expect: the log has the line `backup finished`, followed by two lines of systemd (`Deactivated
successfully`, `Finished …`); `NEXT` in the timer list is 20:30 UTC, or the same moment in the
server's own time zone (03:30 in Vietnam); and the drill, which restores the newest backup into a
temporary database, ends with `restore drill passed`.

> **The service starts at most 3 times in 12 hours**, counting successful starts, retries and the
> nightly one. After that, systemd refuses, and **tonight's backup would be skipped**. So after
> starting it by hand, and after repairing a failure, always clear the counter:
>
> ```bash
> sudo systemctl stop datenaow-backup.service
> sudo systemctl reset-failed datenaow-backup.service
> ```
>
> After a failure the service tries again by itself, 10 minutes apart. During that time
> `systemctl start` seems to hang; press `Ctrl+C` and use these two lines. For any other extra
> backup run `/opt/datenaow/deploy/backup.sh`, which is not counted.

**Warnings when something stops** (recommended; untested). Use any monitoring service, for example
[Healthchecks.io](https://healthchecks.io/docs/) for the backup:

- an uptime check of `https://app.example.com/api/v1/health` every 5 minutes;
- a check that expects a signal **every day**, with a few hours of grace. Give its address to
  the backup: `sudo systemctl edit datenaow-backup.service`, and between the comment lines
  write

  ```ini
  [Service]
  Environment=BACKUP_PING_URL=https://hc-ping.com/your-check-id
  ```

  Then start the service once more by hand and clear the counter (the box above). Expect: the
  check turns green.

**Your admin account.** Sign up at `https://app.example.com` with your own email address, then:

```bash
cd /opt/datenaow/deploy
docker compose exec backend make_admin you@example.com
```

Expect: `Đã cấp quyền admin cho you@example.com`. Sign out and in again; `/admin/places` opens.
`không có tài khoản nào với email …` means that nobody signed up with that address.

Enter real places and gift ideas in `/admin`. **Never load `backend/seeds/dev_*.sql`** here:
those are made up.

### 5.3 Checks before you invite anyone

None of these has been run against a real server (untested).

- [ ] **HTTPS:** `https://app.example.com` opens without a warning, and `http://app.example.com`
  ends up there too.
- [ ] **Only three open ports.** On your computer:

  ```powershell
  22,80,443,2019,5432,8080 | ForEach-Object { "$_ " + (Test-NetConnection 203.0.113.10 -Port $_ -WarningAction SilentlyContinue).TcpTestSucceeded }
  ```

  Expect: `True` for 22, 80 and 443, `False` for the others.
- [ ] **A real email over TLS. This way of sending has never delivered a real message.**
  Open `/forgot-password` and ask for a reset of your own account, at a Gmail address if
  possible. Expect: the email arrives within a minute, not in spam; **Show original** in Gmail
  says `PASS` for SPF, DKIM and DMARC; the link works once and not a second time. Nothing
  arrived? The page never says so, the log does. Wait 30 seconds, then:

  ```bash
  cd /opt/datenaow/deploy
  docker compose logs --since 10m backend | grep 'password reset'
  ```

  | Log line contains | Meaning |
  |---|---|
  | `password reset requested` only | Resend took the email: look at **Emails** in Resend, and in spam |
  | no line at all | no account has this address, or you asked more than 3 times in an hour |
  | `email failed` … `permanent SMTP reply` | wrong API key, or the domain in `SMTP_FROM` is not verified |
  | `email failed` … `transient SMTP reply` | temporary refusal: wait, and check the daily limit in Resend |
  | `email failed` … `timeout` or `connection or protocol error` | port blocked, or `SMTP_PORT` and `SMTP_TLS` do not match |

- [ ] **Sign-in limit per person.** At home, sign in 6 times with a wrong password: the sixth
  time the app says there were too many attempts. On a phone with mobile data, the same email
  address still gets the normal "wrong password" answer. (At home this account now has to wait
  15 minutes.)
- [ ] **Restart.** `sudo reboot`, wait two minutes, then the app opens, and
  `systemctl list-timers datenaow-backup.timer` still lists the timer.
- [ ] **Two real phones:** link two accounts, pick a place together and watch it update by
  itself, allow the location.
- [ ] `restore-drill.sh` has passed, and the legal points at the top are done.

After two weeks without trouble, browsers may insist on HTTPS for a year: put
`HSTS_MAX_AGE=31536000` into `deploy/.env` (remove the `#`) and run `docker compose up -d web` in
`deploy/`. This is hard to take back: for a year browsers would refuse the app without a valid
certificate.

### 5.4 Exit codes of `deploy.sh`

`echo $?` right after the script shows the code. **The last lines on the screen matter more
than the number.** When the backup fails, `deploy.sh` ends with the message and code of Docker or
restic, and does not explain that it was the backup.

For every line except 0 and those marked "new version", the running app was not touched.

**Never run the setup blocks of 4.2 and 4.4 again** to repair something: edit the value with `nano`,
or restore a lost file from the password manager.

| Code | Message | Meaning | What to do |
|---|---|---|---|
| 0 | `deployed …` | done | |
| 1 | `FAILED to start …` or `The backend stopped …` | **new version** is in place and broken | read the log above it; then the last line says whether you can go back ([5.5](#55-going-back)) |
| 1 | `The containers run, but … does not answer` | **new version** runs, but not reachable from outside | DNS, firewall, `docker compose logs web` |
| 1 or 18 | `failed to resolve reference …` or `manifest unknown` | no images for this commit | wait for `publish` (5.1) |
| 1 or 18 | `denied` or `unauthorized` | the images are not public any more | on GitHub, set both packages to public |
| 1 | `required variable … is missing a value` | `.env` is incomplete | fill it in with `nano deploy/.env` (table in 4.2) |
| 2 | `the checkout has local changes` | files in the clone were edited | `git status` shows which |
| 2 | `deploy/.env has no IMAGE_TAG= line` | the line, or the whole file, is missing | add the line with `nano`, or restore the file |
| 2 | `usage: …` | wrong argument | |
| 3 | `REFUSED: the database has migrations this commit does not know` | this commit is too old for the database | [5.5](#55-going-back) |
| 3 | `REFUSED: … but the database is empty` | the data is not where it should be | **do not delete anything**; look at `docker volume ls`; if it is really gone, section 6 |
| 4 | `This commit adds migrations` | needs your consent | 5.1 |
| 10 | `repository does not exist` | backup: wrong `RESTIC_REPOSITORY`, or never ran `restic init` | `nano deploy/.env.backup`; `restic init` only for a new bucket (4.4) |
| 11 | `unable to create lock` | backup: another backup has been running for over 10 minutes | wait, run again |
| 12 | `wrong password or no key found` | backup: wrong `RESTIC_PASSWORD` | put in the one from the password manager |
| 125 | `open .env.backup: no such file` | backup: no settings | never made: 4.4; lost: restore it |
| 127 | `backup.sh: No such file` | commit older than `7060f77` | choose a newer one |
| 1, 3 or other | a message of `restic` or `pg_dump` | backup failed or is incomplete | run `./deploy/backup.sh` alone until it works |

In all those cases the clone now stands on a commit that is not running. If you do not go on,
return to the running one:

```bash
cd /opt/datenaow
git checkout --detach "$(sed -n 's/^IMAGE_TAG=//p' deploy/.env)"
```

### 5.5 Going back

**Without new migrations** (the script says `Rollback possible`, or you never needed
`--with-migrations`): deploy the older commit.

```bash
cd /opt/datenaow
git checkout --detach <previous good commit> && ./deploy/deploy.sh
```

After a failed deployment that commit is in `deploy/.last-good`. After a successful one the
script printed it; `git reflog` shows it too.

**With new migrations** (`NO rollback`, or exit code 3): the old version would not start,
because it does not know the new database. Repair forward: undo or fix the change in the code
with a new pull request, **keep the migration file**, merge, wait for `publish`, deploy.

Last resort: restore the backup from just before that deployment, together with the old commit
([6.2](#62-restore-on-this-server); watch for "older version" there). **Everything users saved
since then is lost.**

### 5.6 Logs and everyday commands

From `/opt/datenaow/deploy`:

| Command | Shows |
|---|---|
| `docker compose ps` | the three services; all should be `healthy` |
| `docker compose logs --tail 100 backend` | the app; `-f` follows, `--since 1h` limits |
| `docker compose logs --tail 100 web` | certificates and proxy errors; visits are not logged, on purpose |
| `docker compose logs --tail 100 postgres` | the database |
| `sudo journalctl -u datenaow-backup.service -n 50 --no-pager` | backups |
| `docker compose restart backend` | restarts the app; does **not** read `.env` again |
| `docker compose up -d --wait` | applies a changed `.env` |
| `docker compose stop` / `docker compose up -d --wait` | pauses the app / starts it again; data stays |

Each deployment starts new containers, and the old logs are gone. Save what you need first.

> **DANGER: these can delete all data for good. Some ask first: answer `n`. Never run them here:**
> `docker compose down --volumes` (or `-v`), `docker volume prune -a`,
> `docker system prune --volumes`, `docker volume rm datenaow-prod_…` (except in 6.3).

---

## 6. Restoring for real

The commands of 6.2, its undo, and the broken database in 6.3 were run with a local backup
repository, not with B2. Untested as a whole: 6.2 together with an older version, and the move to
a new server.

### 6.1 Read this first

- Everything written **after** the chosen backup is gone: at worst one day.
- Data that users deleted after that backup **comes back**, and so do old passwords. Delete it
  again as soon as the app offers it (plan 6).
- **Stop the timer first and do not run `backup.sh`** until the restored app is checked. Each
  backup also removes all those that are more than 21 days older than it. If backups had been
  stopped for weeks, one new backup can remove exactly those you need.
- **Turn the timer on again afterwards**, whichever way it ends. Each way out below says so.
- Want only to know whether backups work? Use `restore-drill.sh`, which touches nothing.

### 6.2 Restore on this server

The old database is renamed, not deleted, so you can go back until the last step. Stay in one
window for all steps.

**1. Choose a backup.** Turn the nightly backup off:

```bash
sudo systemctl stop datenaow-backup.timer
```

```bash
cd /opt/datenaow/deploy
restic() { docker run --rm --env-file /opt/datenaow/deploy/.env.backup --hostname datenaow restic/restic:0.20.0 "$@"; }
restic snapshots
SNAPSHOT=latest        # or an ID from the list; times are in UTC
```

Going back to an **older version** of the app too (5.5)? Then not `latest`, which may already
contain the new migrations. Take the snapshot that `deploy.sh` made at the start of the **first**
run with `--with-migrations`, just before it changed the database: compare the times. Then type
`SNAPSHOT=<that ID>`.

No suitable backup, or changed your mind? `sudo systemctl start datenaow-backup.timer`, and
nothing has changed.

**2. Fetch it** into a temporary volume and load it into a second database. The app keeps
running meanwhile.

```bash
docker volume create datenaow-restore
docker run --rm --env-file .env.backup -v datenaow-restore:/restore \
  restic/restic:0.20.0 restore "$SNAPSHOT" --host datenaow --tag datenaow --target /restore
docker compose exec -T postgres createdb -U datenaow datenaow_restored
docker run --rm -v datenaow-restore:/restore:ro postgres:18.7 cat /restore/backup/db/db.dump |
  docker compose exec -T postgres pg_restore -U datenaow -d datenaow_restored --exit-on-error
docker compose exec -T postgres psql -U datenaow -d datenaow_restored \
  -c 'SELECT count(*) AS users, max(created_at) AS newest FROM users'
```

Expect: `Summary: Restored …`, no error from `pg_restore` (it prints nothing), and a believable
number of users. If not, stop: the app has not changed yet. Before you try again, or to give up:

```bash
docker compose exec -T postgres dropdb -U datenaow --if-exists datenaow_restored
docker volume rm datenaow-restore
sudo systemctl start datenaow-backup.timer      # only when you give up
```

> **DANGER: from here on the restored data replaces the current data.** The app is offline until
> step 5.

**3. Swap the databases.**

```bash
docker compose stop web backend
docker compose exec -T postgres psql -U datenaow -d postgres -v ON_ERROR_STOP=1 \
  -c 'ALTER DATABASE datenaow RENAME TO datenaow_before_restore' \
  -c 'ALTER DATABASE datenaow_restored RENAME TO datenaow'
```

Expect: `ALTER DATABASE` twice.

**4. Put the photos back.** Photos that exist now stay. `10001` is the user that the app runs
as; without `chown` it could not save new photos.

```bash
docker run --rm -v datenaow-restore:/restore:ro -v datenaow-prod_uploads:/uploads postgres:18.7 \
  bash -c 'cp -a /restore/backup/uploads/. /uploads/ && chown -R 10001 /uploads'
```

**5. Start.** Use **one** of these two.

*Older version as well (5.5):* deploy the old commit. The script makes a backup of the restored
data itself.

```bash
cd /opt/datenaow
git checkout --detach <old commit> && ./deploy/deploy.sh
cd deploy
```

*Otherwise:* start the same version. It brings an older database up to date by itself.

```bash
docker compose up -d --wait
curl -sS "$(docker compose exec -T backend printenv APP_BASE_URL)/api/v1/health"; echo
```

Expect: `{"status":"ok","database":"ok"}`. Sign in and look at a few plans and photos.

**Not what you wanted?** Undo it:

```bash
docker compose stop web backend
docker compose exec -T postgres psql -U datenaow -d postgres -v ON_ERROR_STOP=1 \
  -c 'ALTER DATABASE datenaow RENAME TO datenaow_restored' \
  -c 'ALTER DATABASE datenaow_before_restore RENAME TO datenaow'
```

Start the version that belongs to this data. Same version as before: `docker compose up -d --wait`.
If you deployed an older one in step 5, deploy the newer one again:

```bash
cd /opt/datenaow
git checkout --detach <newer commit> && ./deploy/deploy.sh
```

Then, also if that failed, remove the restored copy and turn the nightly backup on:

```bash
cd /opt/datenaow/deploy
docker compose exec -T postgres dropdb -U datenaow datenaow_restored
docker volume rm datenaow-restore
sudo systemctl start datenaow-backup.timer
```

**6. Happy with the restored app?** On the same day, turn the nightly backup on and make one now:

```bash
sudo systemctl start datenaow-backup.timer
./backup.sh
```

Expect: `backup finished`.

**7. Clean up** within a few days: both copies hold personal data.

> **DANGER: this deletes the data from before the restore for good.**

```bash
docker compose exec -T postgres dropdb -U datenaow datenaow_before_restore
docker volume rm datenaow-restore
```

### 6.3 The server is gone, or the database does not start

**New server** (also for a planned move):

1. Planned move only: on the old server run `sudo systemctl disable --now datenaow-backup.timer`,
   then `docker compose stop web backend` and `./backup.sh` in `deploy/`. Two running servers
   would take in different data. Giving up the move later? Point the `A` record back, and on the
   old server run `docker compose up -d --wait` and
   `sudo systemctl enable --now datenaow-backup.timer`.
2. Do section 3 on the new server, and 4.1.
3. `cd /opt/datenaow/deploy`. Create `.env` and `.env.backup` there (for each:
   `install -m 600 /dev/null <file>`, then `nano <file>`) from the **copies in the password manager**. Empty the value after `IMAGE_TAG=`. Do
   **not** run `restic init` and do not make new secrets. Copy the `restic()` line from 6.2;
   `restic snapshots` must list your backups.
4. Point the `A` record to the new address (2.1), and wait until `Resolve-DnsName` shows it.
5. Deploy the newest commit (5.1). This starts an empty app: exit code 0. Do **not** enable the
   timer yet.
6. Do 6.2, steps 1 to 5 (`systemctl stop` complains that the timer is not loaded: fine).
7. Do "Backups every night" in 5.2 instead of step 6, and set `BACKUP_PING_URL` again: it was
   stored on the old server only. Then 6.2, step 7.
8. Run the checks in 5.3. Then delete the old server.

**Same server, but PostgreSQL does not start** (`docker compose logs postgres`; first make sure
that the disk is not full: `df -h`). First make sure that there is a backup:

```bash
cd /opt/datenaow/deploy
restic() { docker run --rm --env-file /opt/datenaow/deploy/.env.backup --hostname datenaow restic/restic:0.20.0 "$@"; }
restic snapshots
```

Expect: your backups, the newest from the last night on which the database still worked. No backup
at all? Stop here.

Keep a copy of the broken files:

```bash
sudo systemctl stop datenaow-backup.timer
docker compose down                 # without --volumes!
docker run --rm -v datenaow-prod_postgres-data:/from:ro -v datenaow-broken-db:/to postgres:18.7 \
  cp -a /from/. /to/ && echo copied
```

Expect: `copied` on the last line. **If it is missing, stop:** the copy failed, and the original is
untouched. Free some disk space, run `docker volume rm datenaow-broken-db`, and repeat the block. To
give up instead: `docker compose up -d`, and `sudo systemctl start datenaow-backup.timer`.

> **DANGER: this deletes the database files.** Only go on with `copied` above and a good backup.

```bash
docker volume rm datenaow-prod_postgres-data
docker compose up -d --wait postgres
```

Then 6.2. When everything is fine again: `docker volume rm datenaow-broken-db`.

### 6.4 Backups were deleted: get them back from B2

**(untested)** Only the syntax of the commands was checked.

After a break-in or a mistake, hidden files survive for **7 days**. Act in this order:

1. **Stop the clock.** On the B2 website set the bucket's **Lifecycle Settings** to **Keep all
   versions of the file**.
2. **Lock the intruder out:** delete the key `datenaow-server` under **Application Keys**.
3. On a fresh server with enough disk (section 3, and 4.1), copy the repository as it was
   **before** the deletion. Put `.env.backup` from the password manager into
   `/opt/datenaow/deploy`. Make a new, temporary B2 key that can only **read** this bucket. Pick a
   time at which no backup was running.

```bash
cd /opt/datenaow/deploy
read -rp 'key ID: ' RCLONE_B2_ACCOUNT
read -rsp 'key (not shown): ' RCLONE_B2_KEY
export RCLONE_B2_ACCOUNT RCLONE_B2_KEY
```

```bash
mkdir -p ~/rescued
docker run --rm -e RCLONE_B2_ACCOUNT -e RCLONE_B2_KEY -v ~/rescued:/data rclone/rclone:1.76.1 \
  copy :b2:datenaow-backup-example/datenaow /data --b2-version-at 2027-01-05T12:00:00+07:00
docker run --rm --env-file .env.backup -e RESTIC_REPOSITORY=/repo -v ~/rescued:/repo:ro \
  restic/restic:0.20.0 snapshots --no-lock
```

   Expect: the second command lists the lost backups
   ([rclone docs](https://rclone.org/b2/#versions)).
4. Do 6.3 "New server", **steps 3 to 6 only**, with these changes: skip `restic snapshots` and set
   `SNAPSHOT` to an ID from the list above; in 6.2, step 2, add
   `-e RESTIC_REPOSITORY=/repo -v ~/rescued:/repo:ro` after `--env-file .env.backup`, and
   `--no-lock` after `restore`.
5. Create a **new** bucket and key (4.3) and put them into `.env.backup` with `nano`. After a
   break-in also put in a new `RESTIC_PASSWORD` (`openssl rand -hex 32` prints one). Save the file
   in the password manager, then run `restic init` (with the `restic()` line from 6.2).
6. Now do steps 7 and 8 of 6.3: backups every night, the drill, the checks.
7. Only when the drill has passed, delete the old bucket, the temporary key, and the copy with
   `sudo rm -rf ~/rescued`. Until then deleted data is kept longer than the promised 30 days.

After a break-in also change every other secret (section 7), and never use the old server again.

---

## 7. Changing secrets

When: at once if a secret may have leaked. After each change, update the password manager.
All commands run in `/opt/datenaow/deploy`. "Check the app" means: `docker compose ps` shows
three `healthy` services and the app opens.

**`JWT_SECRET`** (proves who is signed in). Nobody has to sign in again: the app gets a new pass
by itself.

```bash
sed -i "s/^JWT_SECRET=.*/JWT_SECRET=$(openssl rand -hex 32)/" .env
docker compose up -d --wait backend
```

**`KEYWORD_USER_SECRET`** (counts people in the list of unknown phrases). Old and new counts must
not mix, so the list is emptied.

> **DANGER: the list in `/admin/unrecognized-keywords` is deleted for good.** Note down what you still
> want to add to the dictionary.

```bash
docker compose stop backend
docker compose exec -T postgres psql -U datenaow -d datenaow -v ON_ERROR_STOP=1 \
  -c 'TRUNCATE unrecognized_keywords CASCADE'
sed -i "s/^KEYWORD_USER_SECRET=.*/KEYWORD_USER_SECRET=$(openssl rand -hex 32)/" .env
docker compose up -d --wait backend
```

Expect: `TRUNCATE TABLE`.

**`POSTGRES_PASSWORD`**. First in the database, then in `.env`; changing only `.env` locks the app
out.

```bash
NEW=$(openssl rand -hex 32)
echo "ALTER ROLE datenaow PASSWORD '$NEW';" |
  docker compose exec -T postgres psql -U datenaow -d datenaow -v ON_ERROR_STOP=1
```

Expect: `ALTER ROLE`. Only then, in the same window:

```bash
sed -i "s/^POSTGRES_PASSWORD=.*/POSTGRES_PASSWORD=$NEW/" .env; unset NEW
docker compose up -d --wait
```

**Resend key** (`SMTP_PASSWORD`). Create a new key in Resend, put it into `.env` with `nano`, run
`docker compose up -d --wait backend`, and send yourself a reset email (5.3). Then delete the old
key in Resend.

**B2 key** (untested). Create a new one as in 4.3 (another name, same five capabilities), put both
values into `.env.backup` with `nano`, and run `./backup.sh`. Expect `backup finished`. Then
delete the old key at B2.

**`RESTIC_PASSWORD`**. Add a second password, switch, remove the first:

```bash
restic() { docker run --rm --env-file /opt/datenaow/deploy/.env.backup --hostname datenaow restic/restic:0.20.0 "$@"; }
NEW=$(openssl rand -hex 32); echo "$NEW"      # save it in the password manager now
docker run --rm -i --env-file .env.backup restic/restic:0.20.0 \
  key add --new-password-file /dev/stdin <<< "$NEW"
```

Expect: `saved new key with ID …`. Only then:

```bash
sed -i "s/^RESTIC_PASSWORD=.*/RESTIC_PASSWORD=$NEW/" .env.backup; unset NEW
restic key list
```

Expect: two lines; `*` marks the new key. Remove the **other** one:

```bash
restic key remove <ID of the line without *>
restic snapshots
```

Expect: `removed key …`, and your backups are still listed. This does not help
against someone who already had the old password **and** could read the bucket: then start over
with a new bucket, key and password as in 6.4, step 5, make a backup, run the drill, and delete the
old bucket.

---

## 8. Regular work

**Every month**

```bash
sudo apt update && sudo apt upgrade         # also updates Docker: the app restarts
ls /var/run/reboot-required 2> /dev/null && sudo reboot
```

After that (log in again if it restarted):

```bash
cd /opt/datenaow/deploy
docker compose ps
restic() { docker run --rm --env-file /opt/datenaow/deploy/.env.backup --hostname datenaow restic/restic:0.20.0 "$@"; }
restic snapshots
df -h /
```

- [ ] The app opens; `docker compose ps` shows three `healthy` services.
- [ ] `restic snapshots`: the newest is from last night, the oldest is not more
  than 22 days old.
- [ ] `df`: less than 80% used. To free space, remove old images with
  `docker image prune -a` (it keeps those in use and no data; others are downloaded again).
- [ ] The units are still those of the clone. Expect no output:
  `for u in service timer; do diff /opt/datenaow/deploy/systemd/datenaow-backup.$u /etc/systemd/system/; done`.
  Otherwise copy them again, as in 5.2.
- [ ] GitHub, **Security**: Dependabot alerts. The images and libraries are pinned, so fixes come
  only with a new version that you deploy. (Turn alerts on once, under **Settings**, **Advanced
  Security**.)
- [ ] B2 and Resend: still within the free amounts.

**Every three months**

- [ ] `/opt/datenaow/deploy/restore-drill.sh` ends with `restore drill passed`.
- [ ] The password manager still has the right `RESTIC_PASSWORD`: the `read` line in 4.4 says
  `same`.
- [ ] The bucket still has the 7-day rule, and the key still has no `deleteFiles` (4.3).

**How long deleted data lives on:** backups are kept for 21 days, counted back from the newest
one. Add up to a day until the next backup, 7 days hidden at B2 and a day until B2's daily
clean-up: **at most 30 days** (#81). This holds only while backups run every night and the
lifecycle rule is set; when backups stop, nothing expires. B2's part has not been checked
with a real bucket: a month after the start, **Browse Files** should show no hidden file older
than about 8 days.

**Someone asks you to delete their account?** There is no command for it here, on purpose. A
hand-written `DELETE` can hit the partner's data or leave parts behind, because the order of the
linked tables has not been checked. Plan 6 adds deletion to the app, and its operating guide
`docs/privacy-operations.md`.
