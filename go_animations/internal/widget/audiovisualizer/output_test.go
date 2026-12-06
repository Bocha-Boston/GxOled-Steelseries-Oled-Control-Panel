package audiovisualizer

import (
	"strings"
	"testing"
)

func TestTheOutputChoiceDecidesFollowingAndTheDevice(t *testing.T) {
	defer SetOutput(OutputAuto)
	cases := []struct {
		flag    string
		follows bool
		device  string
	}{
		{"", true, ""},
		{OutputAuto, true, ""},
		{OutputDefault, false, ""},
		{"{0.0.0.00000000}.{5f1c4a8e-1d2b-4c3a-9e7f-0123456789ab}", false, "{0.0.0.00000000}.{5f1c4a8e-1d2b-4c3a-9e7f-0123456789ab}"},
		{strings.Repeat("x", maxOutputID+1), true, ""},
	}
	for _, c := range cases {
		SetOutput(c.flag)
		if got := followsSound(); got != c.follows {
			t.Errorf("%.20q: follows %v, want %v", c.flag, got, c.follows)
		}
		if got := chosenDevice(); got != c.device {
			t.Errorf("%.20q: device %q, want %q", c.flag, got, c.device)
		}
	}
}
