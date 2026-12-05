## 1. Scanner

- [x] 1.1 `DeepListing` walked once per scan; `Searcher::deep` reads it and reports problems once
- [x] 1.2 `Scanner::scan` fork-join split; results in rule order
- [x] 1.3 Presence counts deep searches
- [x] 1.4 Tests: shared walk and order, presence

## 2. Wrap up

- [x] 2.1 `pwsh scripts/ci.ps1` green; measure an Expert scan in the app
