# WFSim brand and interface guide

Use this guide when adding a page, control, chart or illustration to WFSim.
Start with the closest existing screen. A player should recognize the site,
find the result and know what to press next, even on a phone.

**Open [the component preview](brand-preview.html) from a local checkout**
in a browser. Switch themes, inspect colors, type and spacing, and try the sample
controls. It reads the [app stylesheet](../web/src/static/style.css) directly.
No server, account or build is needed. For a working example, compare
[Together](https://wfsim.app/compute) with
[the contributors table](https://wfsim.app/contributors).

## What you can decide

| Within your feature | Discuss with the founder before changing |
| --- | --- |
| Arrangement of sections, drill-downs and local navigation | Site navigation, the shared header, footer or interaction conventions |
| Original illustrations, medal motifs and the way details open | The name, logo, wordmark, slogan, brand imagery or official endorsement |
| Which existing components to combine, responsive layout and local CSS | Shared palettes, typography, icon language, global selectors or new site-wide components |
| Presentation of a recorded result | What the result means, who qualifies, scoring, privacy or entitlements |

The founder owns brand decisions. Within the agreed feature scope and these
conventions, choose the details yourself. If a change crosses a boundary,
show the existing screen, the proposed change and where else it would appear
in the feature issue. Follow the [contribution process](../CONTRIBUTING.md)
for code review.

## Identity and language

- Write **WFSim** in every language. Keep the same case in titles, prose and
  accessible names. Use the existing topbar wordmark, `WF<span>Sim</span>`
  inside `.brand`. The first two letters follow the text color and **Sim**
  uses `--gold`. The [round logo](../web/src/static/logo.svg) is a separate
  asset. Use the original at its natural aspect ratio. On site, use `/logo.svg`.
- Keep feature names descriptive. A medal is an illustration of an achievement.
  It does not need its own wordmark or a variation of the WFSim logo.
  Independent apps keep their own identity. [TRADEMARK.md](../TRADEMARK.md)
  covers references, distribution and official status.
- Label actions with verbs and results with their subject, unit and period.
  “View standings” and “12 days of contribution” tell the reader what to
  expect. Keep promotional copy in the home hero. Use English source strings,
  the existing translation helpers and official game terms. Leave room for
  translations to wrap. See [page language](UI.md#how-the-page-speaks)
  and [page titles](UI.md#page-titles).

## Build the screen

The contract at the top of [style.css](../web/src/static/style.css) defines
the shared components. Reuse their classes so future theme and sizing changes
reach your feature. Scope layout adjustments to the feature container.

| Need | Use |
| --- | --- |
| A section | `.block` with **sibling** header `.bh` and body `.bb`. Put an `h2` and optional `.sub` in the header. |
| A main action or secondary command | `.run-btn` for the main run, `.ghost-btn` for a secondary action, `.ghost-btn.small` in a compact row. Use links for navigation. |
| A selectable option | `.pchip` with `.sel` for selection. Mirror state in the control's accessible semantics. |
| Search or contextual choices | `.addbar`, `.combo-menu .opt` or the existing `.popover` pattern. Use inline feedback and confirmation. |
| Summary and detail | `.kpi-row` with `.kpi .kv` and `.kl` for key numbers, `.stat-table` for label–value pairs. Use a semantic table for ranked rows. |

For example, the header and body are at the same level so the body can scroll
without moving the heading. This is the pattern used by
[the compute page](../web/src/static/app/73-compute.js).

```html
<section class="block">
  <div class="bh"><h2>Contribution</h2></div>
  <div class="bb">
    <div class="stat-table">
      <div class="row"><span class="k">Points</span><span class="v">1,240</span></div>
      <div class="row"><span class="k">Rank</span><span class="v">18</span></div>
    </div>
  </div>
</section>
```

The default is compact system type, short uppercase section headings,
thin borders and rounded panels. Inherit type and spacing from the component.
Let CSS handle case. Align comparable values and use tabular digits for changing
figures. Center chips with inline flex, an explicit height and line-height 1.

## Reuse behavior as well as styles

A static section needs only markup and the shared stylesheet. For controls,
check the existing JavaScript helpers before adding handlers. The page owns
the selected period, records and eligibility. A reusable control receives
values and labels, presents its state and reports the user's choice.

| Interaction | Starting point | What to exercise |
| --- | --- | --- |
| Searchable choice or nested picker | [`ddButton`, `ddOpen`, `closePopovers`](../web/src/static/app/52-dropdown.js) | Disabled options, search and the parent picker staying open. See [dropdown checks](../scripts/check_dropdowns.mjs). |
| Collapsible content | [`foldBlock`, `wireFolds`, `wireBlockFolds`](../web/src/static/app/70-result-panel.js) | Stable fold IDs and restored state. See [fold checks](../scripts/check_folds.mjs). |
| Search while typing | [`onTyped`](../web/src/static/app/00-boot.js) | Wait for text composition to finish before refreshing matches. |
| Loading status | [`loadingHtml`](../web/src/static/app/03-i18n.js) | Localized status, reduced motion and a stable layout. |
| Overflow in a section | [`hscrollAll`](../web/src/static/app/05-hscroll.js) | Reach the last item on a narrow screen. |

### Component map for live pages

| Need | Reuse | Example |
| --- | --- | --- |
| Filter buttons and mutually exclusive choices | [`filterChip` and `segmentButton`](../web/src/static/app/12-views.js) | [Board axes](../web/src/static/app/14-board-page.js), [library filters](../web/src/static/app/42-build-finder.js) and [ranking periods](../web/src/static/app/17-account.js) |
| A refresh during a gesture | [`filterPress` and `filterFocus`](../web/src/static/app/12-views.js) | [Benchmark](../web/src/static/app/14-board-page.js) and [Build Library](../web/src/static/app/95-build-library.js) |
| An identity on a leaderboard | [`contributorRowInner`](../web/src/static/app/17-account.js) and [`publicIdentityName`](../web/src/static/app/93-community-calculations.js) | [Contributor cards](../web/src/static/app/45-card-page.js) pass `false` for links and personal labels. |
| Build contents, including mod and arcane chips | [`buildCardHtml`](../web/src/static/app/64-sim.js) and [`headlessBuildCardHtml`](../web/src/static/app/83-headless-card.js) | [Saved presets](../web/src/static/app/39-preset-bar.js) and the library |
| A number with a label and optional detail | [`metricCell`](../web/src/static/app/70-result-panel.js) | [Replay](../web/src/static/app/76-damage-pops.js) passes a series key only for values that follow the playhead. |

Keep the control mounted when only its value changes. If an entire row needs
replacement, create one `filterPress` per stable region. Attach its `start`
to pointerdown on that region and return early when `defer()` holds a redraw.
The callback reads current state after the gesture ends. Call `filterFocus`
before replacing buttons, then invoke its returned function after rendering.
Keep each choice's data attributes stable and unique in that region.

Pass plain labels to the renderers. The attribute fragment on a filter button
is markup supplied by the caller. Use fixed attribute names and escape dynamic
values with `escHtml`. Test a tap during refresh, cancellation, keyboard
activation and Escape. See the [benchmark](../scripts/check_board_selection.mjs)
and [library](../scripts/check_build_library.mjs) checks.

## Color and contrast

Use the same CSS variables in light and dark themes. The app supports the
system preference and an explicit `data-theme` on the root element. Read
computed values again when the theme changes if drawing on a canvas.

| Role | Variables |
| --- | --- |
| Page, sections, inset groups and headers | `--plane`, `--surface`, `--panel2`, `--panel3` |
| Main text, secondary text, quiet metadata, separators | `--text`, `--text-2`, `--muted`, `--line` |
| Interaction, selection and brand accent | `--accent` for actions and selection, `--gold` for the wordmark and selective emphasis |
| Positive indicator, positive text, critical state | `--good`, `--good-text`, `--critical` |
| Distinct chart series | `--s1` through `--s8`, with stable labels or a legend |

Keep essential information readable as text. Pair color with a label,
shape, sign or icon. Give an unlabeled icon button an accessible name.
For a medal, try the smallest ranking row first. A reader should be able to
distinguish the period and tier without recognizing metal colors. Preserve
the distinction between achievement icons and role titles. Omit identifying
details from anonymous rows, including tooltips and accessible names.

## Review a change

- Try light, dark and system themes. Check selected, disabled, focused,
  loading, empty and error states. Keep loaded content visible during refresh
  and use `loadingHtml` for initial loading. Respect reduced motion.
- Test a narrow phone and a wide window, with long translations and large
  values. Wrap controls before allowing [local horizontal scrolling](UI.md#a-section-wider-than-the-screen).
  Keep the page itself within the viewport.
- Use touch and keyboard. Check focus, dismissal and visible feedback.
  Keep controls mounted during live updates so a tap finishes on its target.
- Include relevant screenshots in the PR when they help explain a visual
  change. Run the applicable [page checks](CHECKS.md) against `wfsim-web`.
  The preview demonstrates the components in isolation.
