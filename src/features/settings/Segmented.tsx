import { GlassTabs } from "@/components/liquid-glass";

interface SegmentedProps<V extends string> {
  label: string;
  value: V;
  options: readonly { value: V; label: string }[];
  onChange: (value: V) => void;
}

/** A row of exclusive choices that all show at once; use `Picker` for a longer list. */
export function Segmented<V extends string>({
  label,
  value,
  options,
  onChange,
}: SegmentedProps<V>) {
  return (
    <GlassTabs
      aria-label={label}
      size={options.length > 3 ? "md" : "lg"}
      value={value}
      onValueChange={onChange}
      options={options}
      className="w-full [&>*]:min-w-0 [&>*]:flex-1"
    />
  );
}
