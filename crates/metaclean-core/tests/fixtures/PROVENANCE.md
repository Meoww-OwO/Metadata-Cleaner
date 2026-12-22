# Test Fixtures Provenance

The binary fixtures in this directory were copied from the MIT-licensed
https://github.com/szTheory/exifcleaner project (tests/e2e/fixtures).

They are synthetic, contain no personal data, and are used to verify that the
native engine parses and strips metadata from real container structures:

- sample.jpg, orientation.jpg, no_metadata.jpg, color_rgb.png, color_icc_p3.jpg,
  color_icc_p3.png
- sample.png, orientation.png
- sample.webp, webp_xmp.webp, webp_icc.webp, webp_alpha.webp, webp_animated.webp
- sample.gif (GIF.gif from upstream)
- sample.bmp (BMP.bmp from upstream)
- sample.svg (XMP.svg from upstream)
- sample.tif, multipage.tif
- sample.heic, sips.avif (sample-sips.heic and sample-sips.avif from upstream)
- sample.avif (grid-heifenc.avif from upstream)
- sample.mp4, sample.mov (QuickTime.mov from upstream)
- sample.pdf
- zero_byte.jpg, corrupted.jpg (intentional failure inputs)
