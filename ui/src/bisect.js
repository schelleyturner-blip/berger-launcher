// "Find the crashing mod": keep halving the list of suspects until one is left.
// Mods that are not suspects stay on. Each round turns on half of the suspects and off the other half.
export function split(suspects) {
  const half = Math.ceil(suspects.length / 2)
  return { on: suspects.slice(0, half), off: suspects.slice(half) }
}

// After a test run: did it still crash with `on` enabled and `off` disabled?
export function next(suspects, crashed) {
  const { on, off } = split(suspects)
  return crashed ? on : off
}

// Which suspect files must be disabled for this round.
export function disabledFor(suspects) {
  return split(suspects).off
}
