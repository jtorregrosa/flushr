## 1. Scan engine

- [x] 1.1 `ScanEvent::VolumeIndexing`; `Indexes::build` start callback
- [x] 1.2 Options without walk roots (and not deep) scan alongside the index build
- [x] 1.3 Tests: event order (indexing, indexed); the glob option starts before indexing ends

## 2. App

- [x] 2.1 `ScanUpdate::Indexing` / `Indexed`; live counts keep the volume
- [x] 2.2 Hero sentence and status line while indexing; tests

## 3. Wrap up

- [x] 3.1 `pwsh scripts/ci.ps1` green; rebuild the portable
