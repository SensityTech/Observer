import { formatClock, formatDay, knownZone, zoneDate, zoneOffset } from '../i18n/format';
import { useI18n } from '../i18n/I18nProvider';

const browserZone = () => new Intl.DateTimeFormat().resolvedOptions().timeZone;

/** A schedule time in the schedule's zone, as every screen shows it. */
export const useZoned = (zone: string) => {
    const { t, locale } = useI18n();
    const clock = (instant: string | number) => formatClock(locale, instant, zone);
    return {
        clock,
        day: (instant: string | number) => formatDay(locale, instant, zone),
        offset: (instant: string | number) => zoneOffset(locale, zone, instant),
        /** The clock the times read, as said once by what shows them. */
        note: (instant: string | number) =>
            knownZone(zone) === zone
                ? t.schedule.zone(zone, zoneOffset(locale, zone, instant))
                : t.schedule.zoneUnknown(zone),
        /** Whether the clock of this browser reads another time than the server's. */
        elsewhere: (instant: string | number) =>
            zoneOffset(locale, zone, instant) !== zoneOffset(locale, browserZone(), instant),
        /** The time alone when it is today there, with its day otherwise. */
        moment: (instant: string | number, now: number) =>
            zoneDate(instant, zone) === zoneDate(now, zone)
                ? clock(instant)
                : t.schedule.dayTime(formatDay(locale, instant, zone, { weekday: false }), clock(instant)),
    };
};
