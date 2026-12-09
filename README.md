# Clatformer

Пиксельный платформер: зелёные холмы, монеты, ямы и флаг в конце уровня.
Игра написана на **[Ran](https://github.com/ehekufa/ranlang) 1.0.1** и рисуется
через **raylib**. Ни Rust, ни Cargo, ни egui в проекте нет: интерфейс
(меню, пауза, HUD, кнопки) собран руками из примитивов raylib.

![Меню](docs/shots/menu.png)

| | |
|---|---|
| ![Игра](docs/shots/play.png) | ![Прыжок](docs/shots/jump.png) |
| ![Двойной прыжок](docs/shots/boost.png) | ![Пауза](docs/shots/pause.png) |
| ![Подсказка про двойной прыжок](docs/shots/tip.png) | ![Дальше по уровню](docs/shots/later.png) |

## Как играть

| Действие | Клавиатура | Телефон |
| --- | --- | --- |
| бег | `A` / `D` или `←` / `→` | кнопки `◀` `▶` внизу слева |
| прыжок | `Space`, `W`, `↑` | кнопка `▲` внизу справа |
| двойной прыжок | `Space` ещё раз в воздухе | `▲` ещё раз |
| пауза | `Esc`, `P` | кнопка `❚❚` справа сверху |
| заново | `R` (на паузе) | «Заново» в меню паузы |

Двойной прыжок не просто подкидывает: герой получает толчок вперёд, и именно
так берутся дальние пропасти. Есть coyote time (можно прыгнуть сразу после
края) и буфер прыжка (нажатие чуть раньше приземления не пропадает).

Первый раз, когда герой подбегает к полке, до которой одним прыжком не достать,
сверху выезжает подсказка «Двойной прыжок!». Она висит пару секунд, уезжает
обратно вверх и больше не появляется — до следующего «Заново».

## Что внутри

- **Мир не перевёрнут.** Ось Y растёт вниз и в физике, и в отрисовке: герой
  стоит на траве, небо сверху, ямы внизу.
- **Своя земля.** Поверхность — трава из `ground.png`, под ней грунт, стены —
  камень из `stone.png`. Рисуется срезами на тайл 100×100 см, без «квадратной
  плитки».
- **Без врагов.** Только ямы, стены, острова под потолком и 56 монет.
- **Небо градиентом**: от насыщенного синего вверху до почти белого у горизонта,
  с солнцем, облаками и тремя слоями холмов с параллаксом.
- **Экраны**: меню, игра, пауза, финиш. Счёт, монеты, жизни, таймер, прогресс
  уровня.

## Сборка

Нужны: `gcc`, `cmake`, заголовки X11/GL, установленный SDK Ran и собранный
raylib.

```bash
# 1. SDK Ran 1.0.1
curl -fsSL https://codeload.github.com/ehekufa/ranlang/tar.gz/refs/tags/1.0.1 -o ran.tar.gz
mkdir ran-src && tar -xzf ran.tar.gz -C ran-src --strip-components=1
(cd ran-src && bash tools/bootstrap-check.sh "$PWD/../sdk")

# 2. raylib 5.5
curl -fsSL https://codeload.github.com/raysan5/raylib/tar.gz/refs/tags/5.5 -o raylib.tar.gz
mkdir raylib-src && tar -xzf raylib.tar.gz -C raylib-src --strip-components=1
cmake -S raylib-src -B raylib-build -DBUILD_EXAMPLES=OFF -DBUILD_SHARED_LIBS=OFF \
      -DCMAKE_INSTALL_PREFIX="$PWD/raylib"
cmake --build raylib-build --parallel && cmake --install raylib-build

# 3. игра
SINGULARITY_SDK=$PWD/sdk RAYLIB_DIR=$PWD/raylib bash tools/package-clatformer.sh "$PWD/dist/clatformer"
```

Или вручную, одной командой:

```bash
cd game
../sdk/bin/singularity build main.rn --c-source present.c \
    --c-include ../raylib/include --link-search ../raylib/lib --link-lib raylib \
    -o ../clatformer
../clatformer
```

Ассеты (`assets/`) лежат рядом с бинарником: `ground.png`, `stone.png`,
`player.png`, `icon.png`, два шрифта и звуки.

### Android

```bash
ANDROID_HOME=... ANDROID_NDK_HOME=$ANDROID_HOME/ndk/27.2.12479018 \
SINGULARITY_SDK=$PWD/sdk bash tools/package-clatformer-android.sh clatformer.apk
```

Собираются `arm64-v8a` и `x86_64`, APK подписывается debug-ключом. Нужны
build-tools 35.0.0, NDK 27.2.12479018 и `gradle`.

### CI

`.github/workflows/build.yml` собирает Linux, Windows и Android, прогоняет
уровень ботом в headless-режиме и рендерит скриншоты экранов без GPU.
Артефакты: `clatformer-linux-x86_64`, `clatformer-windows-x86_64`,
`clatformer-android-debug`, `clatformer-screens`.

## Проверки без видеокарты

В песочнице без GL и X11 игру всё равно можно проверить:

```bash
CLATFORMER_TEST=headless ./clatformer
# CLATFORMER: done lives=3 coins=25/56 score=6180 seconds=34 x=25412

CLATFORMER_TEST=headless CLATFORMER_CAPTURE=1 ./clatformer
# пишет menu/pause/play/jump/boost/tip/later/result — не картинки, а список
# примитивов, которые игра попросила бы нарисовать raylib
python3 tools/render_scene.py menu menu.png
```

Без видеокарты и без окна проверяются не только физика, но и кнопки:
`tools/smoke/fake_raylib.c` подменяет raylib, тест кликает по очереди
«Играть», иконку паузы, «Продолжить», «Заново» и «В меню», и проверяет, что
каждый клик попал на нужный экран. Именно так ловится зависание или кнопка,
которая съедает нажатие:

```bash
SINGULARITY_SDK=/path/sdk RAYLIB_INCLUDE=/path/raylib/src python3 tools/smoke/check_ui.py
# ui: every button went to the right screen
```

`CLATFORMER_TEST=headless` подменяет ввод ботом: он проходит уровень сам,
поэтому прогон — это тест уровня, физики и правил одновременно.
`CLATFORMER_CAPTURE` включает «сцену» — тот же код отрисовки пишет примитивы в
JSON, а `tools/render_scene.py` собирает из них PNG. Так скриншоты делаются в CI
и на машине без видеокарты.

## Структура

```
game/main.rn    уровень (Amber-таблица), физика, правила, бот
game/present.c  слой raylib: ввод, отрисовка, headless и capture-режимы
android/        CMake + gradle для APK
assets/         картинки, шрифты, звуки (генерируются tools/make_assets.py)
tools/          сборка ассетов, упаковка desktop/Android, рендер сцен
docs/shots/     скриншоты экранов
legacy/         прежняя версия на Rust + macroquad (только для истории)
```

Ассеты собираются из исходников в корне репозитория (`ground.png`, `stone.png`,
`player (standing).png`, `player (animation with the first one together).png`,
`icon.png`):

```bash
python3 tools/make_assets.py
```

## Лицензия

GPL-3.0, см. `LICENSE`. raylib распространяется под zlib, Ran — под MIT.
