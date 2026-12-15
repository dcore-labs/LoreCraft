[English](README.md) · Русский

<p align="center">
  <img src="assets/icons/mascot.png" width="128" height="128" alt="LoreCraft mascot: sea-blue dragon">
</p>

<h1 align="center">LoreCraft</h1>

<p align="center">
  <b>Минималистичная офлайн-мастерская для сценариев, квестов, диалогов и лора на чистом Rust.</b>
</p>

<p align="center">
  Нативный десктопный инструмент без Electron, веб-движков и встроенного ИИ — созданный, чтобы победить страх чистого листа.
</p>

<p align="center">
  <img alt="Status: alpha" src="https://img.shields.io/badge/status-alpha-0080FF?style=flat-square">
  <img alt="Written in pure Rust" src="https://img.shields.io/badge/pure-Rust-b83a24?style=flat-square&logo=rust&logoColor=white">
  <img alt="Platform: Windows" src="https://img.shields.io/badge/platform-Windows-555555?style=flat-square">
  <img alt="Offline-first" src="https://img.shields.io/badge/offline-100%25-00C49A?style=flat-square">
</p>

<p align="center">
  <a href="#обзор">Обзор</a> ·
  <a href="#почему-lorecraft">Почему LoreCraft</a> ·
  <a href="#управление">Управление</a> ·
  <a href="#быстрый-старт">Быстрый старт</a> ·
  <a href="#дорожная-карта">Дорожная карта</a> ·
  <a href="#шрифты-и-стек">Шрифты и стек</a>
</p>

<br>

<p align="center">
  <img src="docs/images/editor.png" alt="LoreCraft: вертикальный граф сцен и инспектор свойств" width="100%">
  <br><sub><b>LoreCraft</b>: вертикальный граф сцен сверху вниз, дерево навигации и инспектор свойств</sub>
</p>

> [!NOTE]
> **Создано, чтобы писать, а не бороться с интерфейсом.** Никаких подписок, облаков и отвлекающих нейросетей — только твой мир, быстрый холст и жёсткие инструменты против писательского ступора.

## Обзор

<table>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/welcome.png" alt="Стартовый экран LoreCraft с недавними файлами и быстрым стартом" width="100%">
  <p align="center"><sub><b>Быстрый старт</b>: работа без принудительного сохранения (<code>Без имени*</code>) и готовые пресеты</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/sprint.png" alt="Режим Спринт 5 мин и шаблон Каркас" width="100%">
  <p align="center"><sub><b>Анти-ступор</b>: шаблон «Каркас» и «Спринт 5 мин» с блокировкой <code>Backspace</code> и <code>Delete</code></sub></p>
</td>
</tr>
</table>

## Почему LoreCraft

- **Вертикальный поток сверху вниз.** Узлы (**Сцена**, **Квест**, **Диалог**, **Лор**) читаются как свиток, а кнопка `+ Ветка` сразу создаёт связанный дочерний узел без возни со стрелками.
- **Против страха чистого листа.** Кнопка **«Каркас»** мгновенно даёт опору для сцены, а **«Спринт 5 мин»** физически отключает удаление текста, чтобы выключить внутреннего критика.
- **Мгновенный натив.** Написан на чистом Rust (`eframe` / `egui`). Собирается в один автономный `.exe` размером ~10–15 МБ со встроенными шрифтами.
- **Открытый формат `.lorecraft`.** Проекты хранятся в читаемом JSON, поддерживается отслеживание изменений (`*`) и защита от случайного закрытия.
- **Комфортная типографика.** Вшиты три бесплатных моноширинных шрифта с кириллицей: `JetBrains Mono`, `PT Mono` и `Courier Prime`.

## Управление

| Действие | Горячая клавиша / мышь |
|---|---|
| Двигать холст | `Пробел + ЛКМ` (или средняя / правая кнопка мыши) |
| Масштаб (зум) | `Колёсико мыши` |
| Сохранить проект | `Ctrl + S` |
| Отменить протягивание провода | `Esc` |
| Режим фокуса (узел на весь экран) | `F11` |

## Быстрый старт

Требуется установленный [Rust](https://www.rust-lang.org/tools/install).

```powershell
# Клонировать и запустить в режиме разработки
git clone [https://github.com/ТВОЙ_НИК/lorecraft](https://github.com/ТВОЙ_НИК/lorecraft)
cd lorecraft
cargo run

# Собрать быстрый автономный .exe (target\release\lorecraft.exe)
cargo build --release
```

## Дорожная карта

- [x] **Этап 1:** Базовый редактор, шрифты, «Каркас», «Спринт 5 мин», счётчик слов
- [x] **Этап 2:** Оболочка в стиле ArtCraft / VectorCraft, формат `.lorecraft`, вертикальный граф и защита от потери правок
- [x] **Этап 3:** Режим фокуса (узел на весь экран), умный «Каркас» под 4 типа, экспорт в `.md` / `.txt` / `.fountain` и мини-плейтест веток

## Шрифты и стек

- **Движок GUI:** `eframe` / `egui`
- **Формат и диалоги:** `serde`, `serde_json`, `rfd`, `image`
- **Встроенные шрифты (SIL OFL 1.1):** `JetBrains Mono`, `PT Mono`, `Courier Prime`
