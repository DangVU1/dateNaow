import { useId, type ReactNode } from 'react';
import type {
  ChatPlaceDto,
  CustomPlaceDto,
  PlaceCardDto,
  PlaceCategory,
} from '../../shared/api/types';
import { CATEGORY_LABELS } from '../admin/placeForm';
import { formatRating, priceRange } from './format';
import styles from './PlaceCard.module.css';

const CATEGORY_ICONS: Record<PlaceCategory, string> = {
  food: '🍜',
  cafe: '☕',
  bar: '🍸',
  activity: '🎳',
  other: '📍',
};

export interface PlaceCardProps {
  /** A catalogue place; a chat card's has `available`. */
  place?: PlaceCardDto | ChatPlaceDto | null;
  /** A place typed in by hand (used when `place` is not given). */
  custom?: CustomPlaceDto | null;
  /** The plan's chosen place: a border and "Đã chốt". */
  confirmed?: boolean;
  /** A short line about the card, e.g. who proposed it. */
  note?: string | null;
  /**
   * What can be done with the card ("Chọn chỗ này", "Thêm vào chat",
   * "Chốt chỗ này"…), decided by the page that shows it.
   */
  action?: ReactNode;
  /** The id of the name element, for a dialog that refers to it. */
  nameId?: string;
}

/**
 * One place: photo (or an icon of its kind), name, district, price per
 * person and rating. Never a distance or coordinates (P33).
 */
export function PlaceCard({
  place = null,
  custom = null,
  confirmed = false,
  note = null,
  action,
  nameId: givenNameId,
}: PlaceCardProps) {
  const ownNameId = useId();
  const nameId = givenNameId ?? ownNameId;
  if (place === null && custom === null) return null;
  // `available` exists only on chat cards; `false` once an admin hid it.
  const unavailable =
    place !== null && 'available' in place && !place.available;
  const classes = [
    styles.card,
    confirmed ? styles.confirmed : null,
    unavailable ? styles.unavailable : null,
  ]
    .filter(Boolean)
    .join(' ');

  return (
    <article
      aria-labelledby={nameId}
      className={classes}
      data-unavailable={unavailable ? 'true' : undefined}
    >
      {place !== null ? (
        place.photo_url !== null ? (
          // The name next to it says what it shows.
          <img
            src={place.photo_url}
            alt=""
            loading="lazy"
            className={styles.photo}
          />
        ) : (
          <span
            role="img"
            aria-label={CATEGORY_LABELS[place.category]}
            className={styles.icon}
          >
            {CATEGORY_ICONS[place.category]}
          </span>
        )
      ) : (
        <span aria-hidden="true" className={styles.icon}>
          ✏️
        </span>
      )}
      <div className={styles.body}>
        {(confirmed || custom !== null) && (
          <span className={styles.badges}>
            {confirmed && (
              <span className={`${styles.badge} ${styles.confirmedBadge}`}>
                Đã chốt
              </span>
            )}
            {place === null && <span className={styles.badge}>Tự nhập</span>}
          </span>
        )}
        <p id={nameId} className={styles.name}>
          {place?.name ?? custom?.name}
        </p>
        {place !== null ? (
          <p className={styles.facts}>
            <span>{place.district}</span>
            <span>{priceRange(place.price_min_vnd, place.price_max_vnd)}</span>
            <span>{`${formatRating(place.rating)} ★`}</span>
          </p>
        ) : (
          <p className={styles.facts}>{custom?.address}</p>
        )}
        {unavailable && <p className={styles.paused}>Chỗ này tạm ngưng</p>}
        {note !== null && <p className={styles.note}>{note}</p>}
        {action}
      </div>
    </article>
  );
}
