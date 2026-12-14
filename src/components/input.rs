use topcoat::{
  Result,
  context::Cx,
  view::{Attributes, StaticClass, View, class, component, view},
};

/// Classes for the input's dimensions, border, and interaction states.
const INPUT: StaticClass = class!(
  "h-9 w-full min-w-0 rounded-lg border border-input bg-transparent px-3 shadow-xs dark:bg-input/30",
  "text-sm transition-[color,box-shadow,border-color] outline-none",
  "placeholder:text-muted-foreground",
  "file:mr-3 file:h-full file:border-0 file:bg-transparent file:text-sm file:font-medium",
  "focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50",
  "aria-invalid:border-destructive aria-invalid:ring-[3px] aria-invalid:ring-destructive/20",
  "disabled:pointer-events-none disabled:opacity-50",
);

/// A styled input.
///
/// Pass input attributes and event handlers through `attrs`. Extra classes are added to
/// the input's classes. It fills its container by default. Set `aria-invalid="true"` to
/// show the error border and focus ring.
///
/// ```ignore
/// view! {
///     input(attrs: attributes! { type="email" placeholder="you@example.com" })
/// }
/// ```
#[component]
pub async fn input(cx: &Cx, #[default] mut attrs: Attributes) -> Result<impl View> {
  Ok(view! { <input class=(class!(INPUT, attrs.remove("class"))) (attrs)> })
}
