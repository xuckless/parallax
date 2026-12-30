# Known gaps: sound, files and the clipboard

Open in the crates of 0.11.3. The rest: [known-gaps.md](known-gaps.md).

- [parallax-picked-files](../plugins/picked-files/README.md): no MIME types on desktops and Apple, a moved item's bookmark needs
  `save_access` again, paths that are not UTF-8 cannot be saved.
- [parallax-audio-playback](../plugins/audio-playback/README.md) and [parallax-microphone](../plugins/microphone/README.md): heard on
  Linux and run on an emulator; Windows, Apple and browsers only compile. When Windows' privacy setting refuses the microphone, a
  recording may be silent instead of an error.
- iOS: images and files on the clipboard are unchecked with other apps on a real iPhone (patch 0300).

---
*Last updated: 2026-12-30 · Audited for Parallax 0.11.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
