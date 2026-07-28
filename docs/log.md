## 2026-07-28

* **Creation**: Established the OKF documentation bundle covering the
  [Firmware Overview](firmware.md), [Hardware Wiring](hardware.md), and
  [Build & Flash](build.md) concepts.
* **Update**: Fixed cross-doc links to be bundle-relative (a leading `/`
  resolves to the repo root on GitHub, not `docs/`), corrected the
  [Firmware Overview](firmware.md) description of `humidity_to_led_mask` to
  match the actual 1/8th-step quantization, and pinned the CI `okf-lint`
  image to a digest for reproducible lint runs.
