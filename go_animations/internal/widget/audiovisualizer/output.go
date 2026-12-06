package audiovisualizer

import "sync"

// GxOled (v1.1.0, see go_animations/UPSTREAM.md): the output the capture listens to, from the renderer's
// --audio-output flag.
//   - "auto" (or nothing): the output that plays. The capture starts on the default output and follows the sound
//     to another one when it stays silent (follow.go).
//   - "default": the default output of Windows, never another one.
//   - anything else: the endpoint ID of one output (IMMDevice::GetId). While that output is not connected the
//     default output is captured instead, without following.
//
// The Linux capture (PulseAudio / PipeWire monitor) ignores the choice.
const (
	OutputAuto    = "auto"
	OutputDefault = "default"
	// maxOutputID bounds an endpoint ID (Windows' own are about 55 characters).
	maxOutputID = 512
)

var (
	outputMu     sync.Mutex
	chosenOutput = OutputAuto
)

// SetOutput chooses the output. Call it before the widget starts; an empty or oversized value means "auto".
func SetOutput(id string) {
	if id == "" || len(id) > maxOutputID {
		id = OutputAuto
	}
	outputMu.Lock()
	chosenOutput = id
	outputMu.Unlock()
}

// followsSound reports whether the capture follows the output that plays.
func followsSound() bool {
	outputMu.Lock()
	defer outputMu.Unlock()
	return chosenOutput == OutputAuto
}

// chosenDevice is the endpoint ID of the chosen output; "" for "auto" and "default", which start on the default
// output.
func chosenDevice() string {
	outputMu.Lock()
	defer outputMu.Unlock()
	if chosenOutput == OutputAuto || chosenOutput == OutputDefault {
		return ""
	}
	return chosenOutput
}
