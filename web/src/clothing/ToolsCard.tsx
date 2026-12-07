import { Switch } from '../components/Switch';
import { useI18n } from '../i18n/I18nProvider';
import { CLOTHING_FEATURES, useClothingFeatures } from './features';

/** The clothing tools beyond Vestium's, each turned on or off for this browser. */
export function ToolsCard() {
    const { t } = useI18n();
    const words = t.clothing.features;
    const features = useClothingFeatures();
    return (
        <section aria-label={words.title} className="card flex flex-col gap-3 p-4.5 max-md:p-4">
            <div className="flex flex-col gap-0.5">
                <h2 className="card-title">{words.title}</h2>
                <p className="text-small text-ink-3">{words.about}</p>
            </div>
            <ul className="flex flex-col gap-3">
                {CLOTHING_FEATURES.map((feature) => (
                    <li key={feature} className="flex items-start gap-3">
                        <Switch
                            id={`clothing-feature-${feature}`}
                            checked={features.isOn(feature)}
                            onChange={(event) => features.set(feature, event.currentTarget.checked)}
                        />
                        <label htmlFor={`clothing-feature-${feature}`} className="flex flex-col gap-0.5">
                            <span className="text-ui font-medium">{words.names[feature].title}</span>
                            <span className="text-small text-ink-3">{words.names[feature].about}</span>
                        </label>
                    </li>
                ))}
            </ul>
        </section>
    );
}
