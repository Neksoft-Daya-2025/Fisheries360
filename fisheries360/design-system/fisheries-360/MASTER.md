# Fisheries 360 interface design system

Applied from the installed UI/UX Pro Max skill, corresponding to [the requested project](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill). Source-only UI pass; runtime, business rules and records are outside this design change.

## Verified guidance and product fit

- Design-system query: `aquaculture enterprise operations dashboard`, density 8. Its minimal/Swiss interface guidance fits this product. The marketing hero/CTA pattern does not fit the ERP and was discarded.
- Narrow style query: `enterprise data dashboard`. Verified result: **Data-Dense Dashboard**, suited to operational dashboards and business reporting.
- Navigation query: `navigation hierarchy dense sidebar`. Applied clear hierarchy and stable location cues. Existing permissions continue to govern visibility.
- References: the skill's `quick-reference.md` and `pro-rules.md` accessibility, typography, icon and interaction guidance. Source review is not a claim of visual, browser or assistive-technology verification.

## Product decisions

Preserve the aquaculture teal identity. Use a dark teal navigation rail, pale neutral workspace, white panels, restrained surface shadows and teal actions. No marketing layouts, decorative animation, external font dependency or added component framework.

Use the supplied template local Instrument Sans with system fallback for offline loading. Main content is 15px; dense tables 13px; secondary content 12px; compact navigation labels 10–11px. Use tabular numbers for financial and production values and right-align numerical columns. Font sizes below 12px are reserved for short metadata labels, not body copy.

Shared tokens are defined once in `styles.css`: background, surface, text, muted text, border, primary/action, success, warning, danger, focus, radius, spacing and transition duration. Spacing follows 4/8/12/16/24/32px; panel radius 14px, form controls 6px. Semantic warning states include readable text; status never relies on colour alone.

## Workspace hierarchy

Keep Overview, Water & IoT, Fish health, Weather and Approvals prominent. Group other modules into collapsible, permission-aware sections. Derive sections from actual module definitions, including Monitoring and both existing workforce group names, so a hardcoded list cannot hide modules. Retain direct hash routes and `aria-current` state.

Use one inline SVG outline icon family. Decorative icons are hidden from assistive technology. Provide visible keyboard focus, an explicit skip-to-main button, a labelled mobile navigation toggle and labelled form controls. At small widths the rail becomes an expandable navigation area; keep farm switching available in the header.

## Data and forms

Use bordered scrollable table regions with column headers, row hover feedback, numerical alignment, readable metadata and contextual empty states. Permission lists use a count plus expandable labelled tags, rather than uninterrupted paragraphs. Built-in roles remain visibly protected.

Use a labelled, scrollable dialog with sticky heading and save area, visible required markers and section headings in long water/threshold forms. Preserve all form IDs, names, submit handlers, validation and API contracts. Keep input text at 16px on small screens. Buttons have visible hover/pressed/disabled/focus states; mobile actions are at least 44px high.

## Responsive and assurance boundary

Source breakpoints: 1600, 1280, 980, 800 and 420px. Tables scroll inside their region; long labels wrap without forcing page overflow. Reduced-motion styles suppress transitions and animation. Print views omit navigation and modal controls.

Per the project routing policy, no browser, screenshots, build, tests, server restart or deployment is part of this source-edit pass. Visual/responsive verification and recompiling the Rust-embedded assets remain separate actions.


## Supplied template integration - December 9, 2026

The user-supplied `tempelate/fsm/laravel` FieldForce template supplies the compiled stylesheet, local fonts, paper/teal/lime tokens, sidebar active treatment, KPI pattern and clipped grid hero. This reference takes precedence over the earlier generic palette. Rust and existing fish workflows remain the application implementation. See `TEMPLATE-INTEGRATION.md` for provenance, coverage and remaining enterprise work. Source adaptation only; no build or browser verification in this pass.
