# Structured perception boundary

The executor owns perception. Its platform adapters normalize native observations
into the versioned types in `proto/v1`; no platform handles cross the boundary.

## Observation flow

1. A task request contains an explicit list of selected targets.
2. A perception adapter observes only those targets and returns an
   `ObservedContext`.
3. The harness checks that the observed target IDs match the selected IDs
   exactly and rejects missing, additional or duplicate targets.
4. The harness creates a reasoning-safe copy before passing context to an AI
   planning provider.
5. The original observation remains available to the executor for later
   application interaction and verification.

## Normalized data

An observation contains target metadata and a list of normalized elements.
Each element carries a stable observation-local ID, semantic role, optional
label/value, sensitivity classification and whether it is actionable. The
source identifies accessibility, application API or visual perception.

## Privacy default

Only content explicitly classified as public is forwarded to the general
reasoning provider. Personal, sensitive and unknown element content is
redacted. Window titles use the same explicit sensitivity classification.
This is a conservative default; future user-controlled privacy policies may
permit more detail for a specific task.

The adapter should collect the smallest amount of information needed for the
task. It should not capture unrelated windows, background applications or
unselected content.

## Current boundary

This change establishes the normalized observation contract and harness
validation. It does not implement native screen capture or operating-system
accessibility APIs. Those implementations must remain behind this port and
must be tested on their target platforms.
