# Interfejs (`src/`)

Svelte 5 (runy), TypeScript, Vite 8. Bez frameworka routingu: własny router w `src/lib/router.svelte.ts` (adresy `#/...`), widoki wybierane w `src/App.svelte`.

## Struktura

| Ścieżka | Co tam jest |
|---|---|
| `src/main.ts`, `Boot.svelte`, `App.svelte` | Start: backend, język, motyw, układ (menu, pasek, dok na telefonie), lista widoków, okna (potwierdzenie, lightbox), pasek aktualizacji. |
| `src/views/` | Strony: `People`, `PersonView`, `PersonEdit`, `TreeView`, `MapView`, `Graves`, `Events`, `Health`, `Duplicates`, `SettingsView`, `DataView` (import i kopia), `Website` (strona rodzinna) i inne. |
| `src/lib/components/` | Części wielokrotnego użytku: `PersonPicker`, `CitationButton`, `GraveEditor`, `FamilyGraph` (cała rodzina), `FamilyTimeline` (oś pokoleń), `Lightbox`, `RichText`, `UpdateBanner`… |
| `src/lib/api.svelte.ts` | `call()`, `app` (wersja danych, info, ustawienia), `summaries()` z pamięcią podręczną, lista metod tylko do odczytu `READ`. |
| `src/lib/load.svelte.ts` | `useLoad(fn)`: ładuje dane i powtarza po każdej zmianie (`app.version`). |
| `src/lib/text.ts` | `norm()`, `haystack()`, `search()`, `words()`: wyszukiwanie po znormalizowanym tekście. |
| `src/lib/citations.ts` | Źródła przy faktach: `FACTS`, `personCites`, `withPersonCites`, `QUALITY`, `perFact()`. |
| `src/lib/updates.svelte.ts` | Aktualizacje programu na komputer (Tauri updater). |
| `src/lib/ui.svelte.ts` | `toast`, okna potwierdzenia, `progress` i `withProgress(etykieta, (report) => …)`: wspólny pasek postępu (`ProgressBar.svelte`) dla każdego wgrywania i importu. Nowe wgrywanie plików: zawsze przez `withProgress`. |
| `src/lib/gedmedia.ts` | Zdjęcia z importu GEDCOM: `imagesFromZip` (fflate), `imagesFromFiles` (folder), `attachGedcomMedia` (dopasowanie ścieżek, `origin: gedcom:<ścieżka>` chroni przed duplikatami, potem `media.link_imported`). |
| `src/lib/assoc.ts` | Role powiązań (chrzestny, świadek…): `ROLES`, `roleLabel(role, reverse)`. |
| `src/lib/basemap.ts` | Podkład każdej mapy: `addBaseMap(L, mapa, styl)`. Style `osm`/`light`/`dark` to wektorowe mapy OpenFreeMap (liberty, positron, dark) z nazwami w języku aplikacji, `topo` to OpenTopoMap; bez WebGL rastrowe CARTO. Nowa mapa: zawsze przez tę funkcję, nie przez `L.tileLayer`. |
| `src/lib/maplibre.ts` | MapLibre ładowany dopiero z mapą; skrypt roboczy wbudowany jako tekst i uruchamiany z adresu `blob:`. |
| `src/lib/cemeteries.ts` | Cmentarze z OpenStreetMap w widocznym fragmencie mapy (Overpass API z zapasowymi serwerami, pamięć podręczna na siatce 0,05°). |
| `src/lib/migrations.ts` | Migracje na mapie: `buildMigrations(węzły, miejsca, osoba, miejsce)`; `homePlaces()` (miejsca urodzeń do trybu „kto z tego miejsca poszedł dalej”). |
| `src/lib/types.ts` | Typy danych silnika (trzymaj w zgodzie z `model.rs` i `query.rs`). |
| `src/lib/i18n/` | Tłumaczenia (niżej). |

## Stan i ładowanie danych

- Po każdym wywołaniu metody, która nie jest w `READ`, `app.version` rośnie, a wszystkie `useLoad` w otwartych widokach ładują dane od nowa.
- `useLoad` trzyma dane jako `$state.raw`: bez głębokiego proxy. Dane z silnika tylko się czyta; zmiana to nowe wywołanie silnika. **Nie modyfikuj `x.data` w miejscu.**
- Duże listy z silnika (osoby, węzły drzewa, dane mapy) zawsze w `$state.raw`. Głębokie `$state` na 20 000 obiektów spowalniało listy kilkukrotnie.
- `summaries()` zwraca jedną, wspólną tablicę skrótów osób dla danej wersji danych (równoległe wywołania czekają na to samo zapytanie).
- Formularze (np. `person` w `PersonEdit`) są w głębokim `$state`, bo używają `bind:value`.
- Adresy z parametrami: `#/people?clan=X`, `#/tree?clan=X` (wyróżniony ród), `#/map?clan=X`, `#/map?mig=1`, `#/map?from=Miejsce` (migracje z jednego miejsca).

## Drzewo „Wokół osoby” (`TreeView.svelte`)

Biblioteka `family-chart` rysuje karty (`cardHtml`); po każdym `updateTree` wywołuj `update()` (nie `chart.updateTree` wprost), bo `decorate()` dokłada klasy: `mr-side` (linia boczna, mniejsza), `mr-br` z `--b1`/`--b2` (kolor linii dziadków), `mr-dim`/`mr-lit` (wybrany ród), a na liniach `mr-ldirect`, `mr-lside`, `mr-lbr`. `lines(id)` liczy linię główną (przodkowie, potomkowie, partnerzy) i numer linii dziadka (0–3) każdego przodka. Wybór „Linie” jest zapamiętany w `localStorage` (`myroots-tree-hl`).

## Wyszukiwanie

`search(list, klucz, tekst, zapytanie, limit, filtr)` z `text.ts` normalizuje tekst każdej pozycji raz na listę (pamięć w `WeakMap` po tablicy) i kończy po `limit` wynikach. Używają go lista osób, `PersonPicker`, `QuickSearch`, zdarzenia, groby. Nowa wyszukiwarka: używaj `search`/`haystack`, nie `norm()` w pętli przy każdym klawiszu.

## Zaawansowany filtr osób (`peoplefilter.ts`)

- Tylko dla redaktorów. Warunki `pole / operator / wartość` (`FilterRule`), łączone przez „i” albo „lub”. Pola: wszystkie tekstowe pola osoby (`query::PERSON_FILTER_FIELDS`, także biografia, notatki i informacje niepotwierdzone), nazwy zdarzeń (`event`), rody (`clans`), zdjęcie profilowe (`photo`) i pola własne (`custom:<grupa>/<pole>`).
- Warunki sprawdza silnik (`people.filter`, odpowiada listą id), chwilę po ostatnim klawiszu i ponownie po każdej zmianie danych. Porównanie bez znaczników HTML, wielkości liter i akcentów. Nieznane pole albo operator nie pasuje do nikogo, więc błąd nigdy nie pokaże wszystkich.
- Zapisane filtry są w `settings.people_filters` (razem z szybkimi filtrami), więc przechodzą z kopią `.myroots` i są wspólne dla redaktorów na serwerze.

## Typy zdarzeń (`eventtypes.ts`)

`EVENT_NAMES()` to jedna mapa znacznik GEDCOM → nazwa w języku aplikacji, używana przy imporcie i eksporcie GEDCOM. Pole „Nazwa zdarzenia” w `PersonEdit` podpowiada te nazwy (`eventSuggestions`) i nazwy już użyte w drzewie (`events.names`); wolny tekst zostaje.

## Tłumaczenia

- Teksty w kodzie po angielsku: `t('…')`, `tn('%d osoba', '%d osoby', n)`, `tx('kontekst', '…')`.
- Stare tłumaczenia z wtyczki: `src/lib/i18n/po/*.po`. Nowe: `src/lib/i18n/app-strings/*.tsv`, wiersz `"tekst angielski" ‖ pl ‖ de ‖ fr ‖ es ‖ it ‖ pt ‖ nl ‖ sv ‖ fi ‖ da ‖ he` (formy mnogie przez ` ¦ `, polski ma 3).
- `npm run i18n` buduje `locales/*.json`; `node scripts/check-i18n.mjs pl` pokazuje brakujące.
- Hebrajski czyta się od prawej: w CSS używaj właściwości logicznych (`inset-inline-end`, `margin-inline-start`).

## Wygląd

Zmienne CSS w `src/app.css` (`--ink`, `--surface`, `--line`, `--radius`, kolory zdarzeń `--ev-*` z `--ev-burial` dla grobów), motyw jasny i ciemny. Kolory drzewa: `--tree-bg`, `--tree-line`, `--tree-line-main`, `--tree-br1`…`4` (z ustawień Wyglądu, `theme.ts`); widoki drzewa używają ich z domyślnymi wartościami. Ikony: Phosphor (light od 17 px, regular poniżej, fill gdy podano `fill`), komponenty w `src/lib/icons/<Nazwa>.svelte` z tymi samymi propsami co dawniej Lucide (`size`, `strokeWidth` ignorowany, `fill`, `class`). Nowa ikona: dopisz nazwę do `MAP` w `scripts/gen-icons.mjs` i uruchom `node scripts/gen-icons.mjs`. Klasy wyglądu: `.btn` konturowy, `.btn.primary` (jeden na ekran), `.btn.soft`, `.btn.round` (okrągła akcja, ikona z klasą `turn` obraca się przy najechaniu), `.glass` (etykieta na zdjęciu), `.num-thin` (duże cienkie liczby i lata). Szybkie wyszukiwanie: `SearchPalette.svelte`, otwierane z menu i skrótem Ctrl K / Cmd K w `App.svelte`. Animacje wejścia (`.page > *`) mają `animation-fill-mode: backwards`: wypełnienie `both` zostawia kontekst warstw i rozwijane menu chowa się pod kolejną sekcją.
