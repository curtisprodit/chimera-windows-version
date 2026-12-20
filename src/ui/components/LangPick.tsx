import { type DialectPreset, type Lang } from "../../wasm/engine.ts";
import { Menu } from "./Controls.tsx";
import { Chip } from "./Screen.tsx";

const LANGS: { value: Lang; label: string; name: string }[] = [
  { value: "en", label: "EN", name: "English" },
  { value: "tr", label: "TR", name: "Turkish" },
  { value: "es", label: "ES", name: "Spanish" },
  { value: "fi", label: "FI", name: "Finnish" },
];

const DIALECT_LABELS: { value: DialectPreset; label: string }[] = [
  { value: "neutro", label: "Neutro" },
  { value: "rioplatense", label: "Rioplatense" },
  { value: "castellano", label: "Castellano" },
];

/** The language typed words are read in: language chips for a screen's tools. `off` lights none (IPA input). */
export function LangPick(props: { value: Lang; onChange: (l: Lang) => void; off?: boolean; dialect?: DialectPreset; onDialectChange?: (d: DialectPreset) => void }) {
  return (
    <div className="lang-pick" role="group" aria-label="Language">
      {LANGS.map((l) => (
        <Chip key={l.value} on={!props.off && props.value === l.value} onClick={() => props.onChange(l.value)} title={l.name} aria-label={l.name}>
          {l.label}
        </Chip>
      ))}
      {!props.off && props.value === "es" && props.dialect && props.onDialectChange && (
        <Menu
          label="Accent"
          value={props.dialect}
          options={DIALECT_LABELS}
          onChange={props.onDialectChange}
        />
      )}
    </div>
  );
}
