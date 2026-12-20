# Third-party notices

The Fuseau code licenses apply to the project’s own code. Bundled assets and dependencies retain their respective licenses.

## Cities

[GeoNames](https://www.geonames.org/) provides the [geographic data](https://download.geonames.org/export/dump/) under [Creative Commons Attribution 4.0 International](https://creativecommons.org/licenses/by/4.0/).

Fuseau combines the cities15000, admin1CodesASCII and countryInfo tables. It omits records without a time zone, selects fields, rounds coordinates to three decimal places, adds search aliases, and sorts by population. The result is distributed as assets/cities.tsv and embedded in the executable. See tools/build_cities.py for the conversion.

## Rooms

The rooms the ray-traced cases mirror are high-dynamic-range panoramas from [Poly Haven](https://polyhaven.com/hdris), released under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/): Photo Studio 01, Studio Small 02, Studio Small 08, Photo Studio Broadway Hall and Paul Lobe Haus.

Fuseau turns each to the watch's point of view, evens out its brightness, caps its lamps and reduces it to a 256 × 128 map with five blurrier levels. The results are distributed as assets/environments/*.env and embedded in the executable. See tools/make_environments.py for the conversion.

## Typefaces

Copyright 2015 the Cormorant Project Authors (github.com/CatharsisFonts/Cormorant).

Cormorant Garamond and the derived Fuseau Dial fonts are distributed under the [SIL Open Font License 1.1](assets/fonts/OFL.txt). The derivation script tools/make_dial_font.py maps digits to lining figures and renames the family. Bundles include the original copyright and OFL text.

## Software

Cargo.lock records dependency versions. Binary packages include DEPENDENCIES.txt with the target-specific crate list, sources and license notices. The listed upstream projects supply their own code under the terms shown there. Where alternate licenses are offered, the package can use the permissive alternative.

The clock uses Jiff and an embedded copy of the [IANA time zone database](https://www.iana.org/time-zones). The moon phase calculation uses a truncated form of the new moon equations in Jean Meeus, *Astronomical Algorithms*, chapter 49.
