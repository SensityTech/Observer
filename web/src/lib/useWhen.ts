import { useI18n } from '../i18n/I18nProvider';

/** When something was, as its day (today, yesterday or the date) and its time. */
export const useWhen = () => {
    const { t, format } = useI18n();
    return (at: string) => {
        const date = new Date(at);
        const time = format.dateTime(date, { dateStyle: undefined, timeStyle: 'medium' });
        const day = new Date(date);
        day.setHours(0, 0, 0, 0);
        const today = new Date();
        today.setHours(0, 0, 0, 0);
        const days = Math.round((today.getTime() - day.getTime()) / 86_400_000);
        const named =
            days === 0
                ? t.common.today
                : days === 1
                  ? t.common.yesterday
                  : format.dateTime(date, { dateStyle: 'medium', timeStyle: undefined });
        const inline = days === 0 ? t.common.todayInline : days === 1 ? t.common.yesterdayInline : named;
        return { day: named, time, both: `${named}, ${time}`, inline: `${inline}, ${time}` };
    };
};
