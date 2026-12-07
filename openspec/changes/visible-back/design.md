## Context

Secondary views (Projects, Settings) return with `Esc` or the top-bar *Back*, which takes the place of *Settings* at the far right. The owner did not see it as the way back.

## Decisions

- **Back where the eye starts reading the view.** A small ghost *‹ Back* (`chevron-left` + `Back`, `t-label`, `text/secondary`, hover `state/hover`) opens the view's header, the usual place for "up one level". It is a plain control, not a breadcrumb: flushr has one level of depth.
- **Keep the top-bar *Back*.** Removing it would change the top bar's contract (one action slot that reads *Settings* or *Back*) and Settings opened from Projects still needs a way out there; two controls with one meaning is acceptable for one level of navigation.
- **No lime.** It is navigation, not a flush action.
- **Figma:** the Figwright plugin was not connected when this was built. The Projects and Settings frames still need the button (instance of a new *Back* component following the Ghost button). Recorded in FIGMA.md as pending.

## Risks / Trade-offs

- Two *Back* controls on one screen → both say the same word and do the same thing; low risk of confusion.
