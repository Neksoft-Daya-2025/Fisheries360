# Weather indications and graphics

Extend MASTER.md with a forecast-first, sky-blue weather surface. Keep teal links, existing workspace typography and familiar controls. This is a source-edit pass under the project routing policy; no runtime, browser, build or test verification is claimed.

## Condition semantics

Map existing Open-Meteo numeric conditions using its [WMO interpretation reference](https://open-meteo.com/en/docs#weathervariables). Include clear/partly cloudy/overcast, fog, drizzle, rain/freezing rain/showers, snow, thunderstorm and hail variants. Code 97 is included. Null, unknown or non-integer codes render “Condition unavailable”, never sunny. Request `is_day` alongside current conditions for the night illustration; cached older responses may lack this optional field until refreshed.

Icons are decorative SVG illustrations beside visible condition names. No emoji, external assets, artificial readings, claimed radar or official warning feed. A pond landscape is decorative, not a camera image. Model air temperature stays separate from measured pond-water temperature.

## Information hierarchy

1. Location, loaded-model condition, large Celsius temperature and condition graphic.
2. Provider/model time and fetched time, with explicit timezone and a stale-cache notice.
3. Humidity, precipitation (with the provider interval), wind speed and surface pressure.
4. Seven forecast-day cards: named condition, high/low temperature, rain probability, rain total and maximum wind.
5. Accessible high/low range plot with numeric labels, dates, text legend and tooltips. Missing temperatures remain unavailable and are not plotted as zero.
6. Links back to pond monitoring and water care; on-site weather logs are separate and collapsible.

The seven-day region is keyboard-focusable and scrolls horizontally when space is limited. Hero, vital cards and secondary panels reflow at narrow widths. The current date is not inferred from browser timezone for a forecast-day label; provider day dates are rendered as calendar dates. Fetched RFC3339 times use the provider timezone when available.

UI/UX Pro Max guidance: the initial weather-visualization UX search had no result. The narrower `accessible chart labels` UX search returned applicable accessible-name guidance; apply it through named scroll regions, visible data labels and an SVG description. The weather-specific composition is a project design decision.
