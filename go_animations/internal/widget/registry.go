package widget

import (
	"sort"

	"github.com/pozitronik/steelclock-go/internal/config"
)

// GxOled adapter: a minimal registry that preserves the upstream widget registration API
// (every widget package registers itself in init) and lets the renderer look types up by name.
var registry = map[string]func(config.WidgetConfig) (Widget, error){}

// Register makes a widget type available under name (called from the widget packages' init).
func Register(name string, constructor func(config.WidgetConfig) (Widget, error)) {
	registry[name] = constructor
}

// Lookup returns the constructor registered for a widget type.
func Lookup(name string) (func(config.WidgetConfig) (Widget, error), bool) {
	constructor, ok := registry[name]
	return constructor, ok
}

// Registered lists the registered widget types in alphabetical order.
func Registered() []string {
	names := make([]string, 0, len(registry))
	for name := range registry {
		names = append(names, name)
	}
	sort.Strings(names)
	return names
}
