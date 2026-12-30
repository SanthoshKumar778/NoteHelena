import { useState, type ComponentProps, type ReactNode } from "react";

const buttonStyles = {
  primary: "ui-primary",
  secondary: "ui-secondary",
  ghost: "ui-ghost",
  danger: "ui-danger",
  chrome: "chrome-button",
};

type ButtonAppearance = {
  variant?: keyof typeof buttonStyles;
  iconOnly?: boolean;
};

export function Button({
  variant = "secondary", iconOnly, className = "", type = "button", ...props
}: ComponentProps<"button"> & ButtonAppearance) {
  return <button type={type} data-icon={iconOnly} className={`ui-button ${buttonStyles[variant]} ${className}`} {...props} />;
}

export function ButtonLink({
  variant = "secondary", iconOnly, className = "", ...props
}: ComponentProps<"a"> & ButtonAppearance) {
  return <a data-icon={iconOnly} className={`ui-button ${buttonStyles[variant]} ${className}`} {...props} />;
}

export function RadioInput({
  label, description, preview, ...props
}: Omit<ComponentProps<"input">, "type"> & { label: string; description: string; preview: "light" | "dark" }) {
  return (
    <label className="preference-tile">
      <span aria-hidden="true" className={`flex h-11 w-12 shrink-0 flex-col gap-1.5 rounded-control border border-caramel/55 p-2 ${preview === "light" ? "bg-beige" : "bg-espresso"}`}>
        <span className="h-1.5 w-full rounded-full bg-caramel" />
        <span className={`h-3 rounded-xs ${preview === "light" ? "bg-ivory" : "bg-mocha"}`} />
      </span>
      <span className="min-w-0 flex-1">
        <span className="block text-sm font-semibold">{label}</span>
        <span className="mt-0.5 block text-xs text-muted">{description}</span>
      </span>
      <input type="radio" className="size-4 shrink-0" {...props} />
    </label>
  );
}

export function Tooltip({
  label, align = "center", children,
}: {
  label: string;
  align?: "center" | "start" | "end";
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
          "tooltip-bubble invisible pointer-events-none absolute top-full z-30 mt-2 max-w-48 rounded-control px-2.5 py-1.5 text-center text-xs leading-snug group-hover/tooltip:visible group-focus-within/tooltip:visible",
          align === "center" ? "left-1/2 w-max -translate-x-1/2" : align === "start" ? "left-0 w-max" : "right-0 w-max",
        ].join(" ")}>
          {label}
        </span>
      )}
    </span>
  );
}
