# Происхождение и условия распространения

Luma 1.2.0-preview.1, изменения от 28 декабря 2026 года. Copyright © 2026 Luma contributors, Smooth contributors. Программа распространяется на условиях [GNU GPL версии 3](LICENSE), без гарантий. Это независимая производная работа. Имена Smooth, Windows и сторонних приложений принадлежат их владельцам. Авторы оригинала не выпускали и не подписывали эти бинарные файлы.

В предварительной версии 1.2 добавлены расписание тем, временное переключение, отдельные параметры установки и профиля, более точное сглаживание силуэта стекла.

База — [fursonek/smooth](https://github.com/fursonek/smooth) в состоянии [54532c464760170e32c128003fa35e560bff170e](https://github.com/fursonek/smooth/tree/54532c464760170e32c128003fa35e560bff170e). На эту дату исходный проект уже был написан на Rust.

| Часть дерева | Происхождение и существенные изменения |
| --- | --- |
| `runtime/` | Новая точка входа Luma, собственные цикл сообщений, однократный таймер Windows, согласование запуска и процесс восстановления. Новый значок, манифест и сборка ресурсов |
| `crates/panels/` | Адаптация приложения Smooth в библиотеку. Сохранены представления, контроллер, обработка ввода, доступность, графические поверхности и поведение панели. Переработаны настройки, установщик, игровой режим, источники данных и приватность. Добавлены lifecycle.rs, vault.rs и request.rs. В 0.6 добавлены перемещение и изменение размера настроек, редактор виджетов и управление стеклом |
| `crates/core/` | Адаптация smooth-core. Добавлены русский язык, разбор запросов на русском, новые начальные настройки, проверка источников, очередь отложенных задач и тесты. В 0.6 добавлены desk.rs, перенос настроек и пресеты |
| `crates/platform/` | Адаптация smooth-platform. Изменены работа с буфером обмена, сочетаниями клавиш, рабочей областью, путями и системной SQLite. Удалён прежний модуль веб-запросов |
| `crates/compose/` | Адаптация smooth-compose. Для вывода в файл выделен растеризатор без диспетчера композиции, добавлены запасные шрифты. В 0.6 переработаны слои стекла, освещение и отложенное преломление фона. Сохранены лицензии MIT и Apache-2.0 |
| `crates/motion/`, `crates/shapes/` | Код Smooth для пружин, геометрии, палитры и анимаций с оригинальными лицензиями MIT и Apache-2.0. Добавлен модуль optics.rs для расчёта текстур стекла |
| `tools/` | Генератор значка и локальная проверка целостности зависимостей и переводов, сборка демонстрации из кадров EXE |

Полный исходный код исполняемых файлов, сценарии сборки и внешние пакеты предоставляются в `Luma-1.0-source.zip`. При передаче EXE сохраняйте сопровождающую документацию, лицензии и доступ к соответствующим исходникам по условиям GPLv3. Вспомогательные инструменты проверки (Wine, Xvfb, SQLite для теста, база RustSec, компиляторы и SDK) в исполняемые файлы не входят.

В версии 0.7 изменены композиция стекла, оптика, размещение виджетов, реакции и настройки интерфейса, управление видимостью, поведение при переходах в полный экран и проверки макетов. Тестовые обои, миниатюры и векторные пиктограммы в генераторе снимков создаются кодом проекта. Внешние изображения и системные значки Apple в пакет не входят.

Версия 0.8 меняет резервирование места через AppBar, модель преломления и анимацию геометрии, добавляет временное скрытие, новые настройки, тесты и диагностические сцены. При разработке изучены [описание шейдера egui-glass](https://github.com/heonny/egui-glass/blob/main/docs/reference.md), [LiquidGlass](https://github.com/OverShifted/LiquidGlass), [liquidglass](https://github.com/ybouane/liquidglass), [эффекты Windows Composition](https://learn.microsoft.com/windows/apps/develop/composition/composition-effects), [CompositionMaskBrush](https://learn.microsoft.com/uwp/api/windows.ui.composition.compositionmaskbrush) и [описание преобразования Win2D](https://github.com/microsoft/Win2D/blob/master/winrt/lib/effects/generated/Transform2DEffect.cpp). Для Luma самостоятельно реализованы обработка кромки в Rust и граф эффектов Windows. Исходники сторонних шейдеров, Win2D и FFmpeg не включены в программу.

Версия 0.9 вводит размещение в свободной системной полосе, расчёт кромки под физический радиус, направленное отражение при наведении и новые сценарии проверки. Для визуального сравнения использованы доклад Apple [Meet Liquid Glass](https://developer.apple.com/videos/play/wwdc2025/219/) и иллюстрации Safari и Пункта управления в [обзоре macOS Tahoe 26](https://www.apple.com/newsroom/2025/06/macos-tahoe-26-makes-the-mac-more-capable-productive-and-intelligent-than-ever/). В поставку не входят код, изображения или видеоматериалы Apple. Внешний вид и расчёт материала разработаны для Luma с учётом возможностей Windows Composition.

Версия 1.0 добавляет индикатор языка ввода, управление рабочим столом через Проводник, кнопки закрытия окон и независимые вкладки меню приложений. Изменены подсветка кромки, градиент под окнами, настройки и диагностика. Исходная база обновления — [Luma 0.9.0](https://github.com/nutellus/Luma/tree/a6386842ed45a5f053553a4d50e62e34d25ab80b). Новых внешних пакетов нет.

Версия 1.1 добавляет формы «Док» и «Плитки», преломление в скруглениях, новые материалы и движение, форматы переноса стиля, корзину, память раскладок и изменение порядка закреплений. За визуальные ориентиры взяты [официальные примеры iOS 26](https://www.apple.com/newsroom/2025/06/apple-elevates-the-iphone-experience-with-ios-26/) и [описание дизайна Liquid Glass](https://www.apple.com/newsroom/2025/06/apple-introduces-a-delightful-and-elegant-new-software-design/). Материалы Apple в файлы программы и демонстрации не входят. Новых внешних пакетов нет.

## Зафиксированные внешние пакеты

Список получен из Cargo.lock и метаданных Cargo для обеих сборок. Правообладатели и полные тексты лицензий содержатся в соответствующих каталогах `vendor/`. Пакеты из таблицы могут использоваться только во время сборки.

| Пакет | Версия | Лицензия по манифесту |
| --- | --- | --- |
| [equivalent](vendor/equivalent-1.0.3/) | 1.0.3 | Apache-2.0 OR MIT |
| [foldhash](vendor/foldhash-0.2.0/) | 0.2.0 | Zlib |
| [hashbrown](vendor/hashbrown-0.17.2/) | 0.17.2 | MIT OR Apache-2.0 |
| [indexmap](vendor/indexmap-2.15.0/) | 2.15.0 | Apache-2.0 OR MIT |
| [itoa](vendor/itoa-1.0.19/) | 1.0.19 | MIT OR Apache-2.0 |
| [memchr](vendor/memchr-2.8.4/) | 2.8.4 | Unlicense OR MIT |
| [proc-macro2](vendor/proc-macro2-1.0.107/) | 1.0.107 | MIT OR Apache-2.0 |
| [quote](vendor/quote-1.0.47/) | 1.0.47 | MIT OR Apache-2.0 |
| [serde](vendor/serde-1.0.230/) | 1.0.230 | MIT OR Apache-2.0 |
| [serde_core](vendor/serde_core-1.0.230/) | 1.0.230 | MIT OR Apache-2.0 |
| [serde_derive](vendor/serde_derive-1.0.230/) | 1.0.230 | MIT OR Apache-2.0 |
| [serde_json](vendor/serde_json-1.0.157/) | 1.0.157 | MIT OR Apache-2.0 |
| [serde_spanned](vendor/serde_spanned-1.1.3/) | 1.1.3 | MIT OR Apache-2.0 |
| [syn](vendor/syn-2.0.119/) | 2.0.119 | MIT OR Apache-2.0 |
| [syn](vendor/syn-3.0.10/) | 3.0.10 | MIT OR Apache-2.0 |
| [toml](vendor/toml-0.9.12+spec-1.1.0/) | 0.9.12+spec-1.1.0 | MIT OR Apache-2.0 |
| [toml](vendor/toml-1.2.3+spec-1.1.0/) | 1.2.3+spec-1.1.0 | MIT OR Apache-2.0 |
| [toml_datetime](vendor/toml_datetime-0.7.5+spec-1.1.0/) | 0.7.5+spec-1.1.0 | MIT OR Apache-2.0 |
| [toml_datetime](vendor/toml_datetime-1.1.3+spec-1.1.0/) | 1.1.3+spec-1.1.0 | MIT OR Apache-2.0 |
| [toml_parser](vendor/toml_parser-1.1.7+spec-1.1.0/) | 1.1.7+spec-1.1.0 | MIT OR Apache-2.0 |
| [toml_writer](vendor/toml_writer-1.2.0+spec-1.1.0/) | 1.2.0+spec-1.1.0 | MIT OR Apache-2.0 |
| [unicode-ident](vendor/unicode-ident-1.0.27/) | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| [version_check](vendor/version_check-0.9.5/) | 0.9.5 | MIT/Apache-2.0 |
| [windows](vendor/windows-0.62.2/) | 0.62.2 | MIT OR Apache-2.0 |
| [windows-collections](vendor/windows-collections-0.3.2/) | 0.3.2 | MIT OR Apache-2.0 |
| [windows-core](vendor/windows-core-0.62.2/) | 0.62.2 | MIT OR Apache-2.0 |
| [windows-future](vendor/windows-future-0.3.2/) | 0.3.2 | MIT OR Apache-2.0 |
| [windows-implement](vendor/windows-implement-0.60.2/) | 0.60.2 | MIT OR Apache-2.0 |
| [windows-interface](vendor/windows-interface-0.59.3/) | 0.59.3 | MIT OR Apache-2.0 |
| [windows-link](vendor/windows-link-0.2.1/) | 0.2.1 | MIT OR Apache-2.0 |
| [windows-numerics](vendor/windows-numerics-0.3.1/) | 0.3.1 | MIT OR Apache-2.0 |
| [windows-result](vendor/windows-result-0.4.1/) | 0.4.1 | MIT OR Apache-2.0 |
| [windows-strings](vendor/windows-strings-0.5.1/) | 0.5.1 | MIT OR Apache-2.0 |
| [windows-threading](vendor/windows-threading-0.2.1/) | 0.2.1 | MIT OR Apache-2.0 |
| [winnow](vendor/winnow-0.7.15/) | 0.7.15 | MIT |
| [winnow](vendor/winnow-1.0.5/) | 1.0.5 | MIT |
| [winresource](vendor/winresource-0.1.34/) | 0.1.34 | MIT |
| [zmij](vendor/zmij-1.0.23/) | 1.0.23 | MIT |
