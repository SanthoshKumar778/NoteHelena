import { useState, type ComponentProps, type ReactNode } from "react";

const buttonStyles = {
  primary: "border-accent bg-accent text-on-accent hover:opacity-90",
  secondary: "border-line bg-ivory text-ink hover:bg-sage",
  ghost: "border-transparent text-muted-ink hover:bg-sage hover:text-ink",
};

type ButtonAppearance = {
  variant?: keyof typeof buttonStyles;
  iconOnly?: boolean;
};

function buttonClass({
  variant = "secondary",
  iconOnly,
  className = "",
}: ButtonAppearance & { className?: string }) {
  return [
    "inline-flex h-9 shrink-0 items-center justify-center gap-2 rounded-control border text-sm font-semibold disabled:cursor-not-allowed disabled:opacity-60",
    iconOnly ? "size-9" : "px-3",
    buttonStyles[variant],
    className,
  ].join(" ");
}

export function Button({
  variant, iconOnly, className, type = "button", ...props
}: ComponentProps<"button"> & ButtonAppearance) {
  return <button type={type} className={buttonClass({ variant, iconOnly, className })} {...props} />;
}

export function ButtonLink({
  variant, iconOnly, className, ...props
}: ComponentProps<"a"> & ButtonAppearance) {
  return <a className={buttonClass({ variant, iconOnly, className })} {...props} />;
}

export function RadioInput({
  label, description, ...props
}: Omit<ComponentProps<"input">, "type"> & { label: string; description: string }) {
  return (
    <label className="flex cursor-pointer items-start gap-3 rounded-control border border-line bg-ivory p-3 has-checked:border-accent has-checked:bg-sage">
      <input type="radio" className="mt-1 size-4 shrink-0 accent-accent" {...props} />
      <span>
        <span className="block text-sm font-semibold">{label}</span>
        <span className="mt-0.5 block text-sm text-muted-ink">{description}</span>
      </span>
    </label>
  );
}

export function Tooltip({
  label, placement = "bottom", children,
}: {
  label: string;
  placement?: "bottom" | "right";
  children: ReactNode;
}) {
  const [dismissed, setDismissed] = useState(false);
  return (
    <span
      className="group/tooltip relative inline-flex"
      onKeyDown={(event) => { if (event.key === "Escape") setDismissed(true); }}
      onFocus={() => setDismissed(false)}
      onPointerEnter={() => setDismissed(false)}
    >
      {children}
      {/* Tooltip text repeats the accessible name on the underlying control. */}
      {!dismissed && (
        <span aria-hidden="true" className={[
          "invisible pointer-events-none absolute z-30 whitespace-nowrap rounded-md bg-ink px-2 py-1 text-xs font-medium text-ivory shadow-panel group-hover/tooltip:visible group-focus-within/tooltip:visible",
          placement === "right" ? "left-full top-1/2 ml-2 -translate-y-1/2" : "right-0 top-full mt-2",
        ].join(" ")}>
          {label}
        </span>
      )}
    </span>
  );
}
