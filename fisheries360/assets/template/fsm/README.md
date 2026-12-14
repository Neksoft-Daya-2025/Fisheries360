# Supplied FieldForce assets

Copied from the user-supplied SmartHR/FieldForce package at `tempelate/fsm/laravel/public/build`.

- `css/style.css` supplies the compiled template stylesheet. Its external Google Fonts import was removed to support the application's self-only content security policy and offline use.
- `css/fonts.css` supplies Instrument Sans declarations. URL prefixes were changed from `/build/` to `/template-assets/`.
- Instrument Sans font binaries are unchanged.

Original template views informing the adaptation: `resources/views/layouts/mainlayout.blade.php`, `partials/sidebar.blade.php`, `partials/topbar.blade.php`, and `index.blade.php`. The template vendor is Dreams Technologies. Retain the supplied package's applicable license; this adaptation does not grant additional redistribution rights.

Only these packaged files are exposed by a Rust asset allowlist. Laravel source, configuration and demo scripts are not served or executed. Fisheries-specific mapping lives in the root `styles.css`, `app.js`, `erp.js` and `onboarding.js`.
