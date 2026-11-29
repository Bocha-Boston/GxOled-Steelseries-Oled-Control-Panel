package config

// GxOled adapter (not upstream): the renderer parses profiles with encoding/json directly and applies the
// upstream per-widget defaults only to the widget types that came after the first four effects, so profiles of
// those four keep producing exactly the frames they always did.

// ApplyWidgetDefaults fills the upstream defaults of one widget (update interval, text settings and the
// type-specific values, as the upstream loader does).
func ApplyWidgetDefaults(w *WidgetConfig) {
	applyWidgetDefaults(w)
}
