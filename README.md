# TaleAxis Engine

Движок правил настольных ролевых игр. Три библиотеки Rust работают без
графического клиента. Приложение передаёт данные системы и команды игроков,
выбирает момент завершения раунда и хранит результат.

| Пакет | Назначение |
| --- | --- |
| [taleaxis-core](crates/core) | Игровое время в секундах и безопасный расчёт остатка срока |
| [taleaxis-rules](crates/rules) | Длительность раунда и перемещение с расходом ресурса |
| [taleaxis-system](crates/system) | Загрузка и проверка JSON-манифеста системы |

## Подключение

Для расчёта шага достаточно добавить в Cargo.toml одну зависимость.

```toml
[dependencies]
taleaxis-rules = { git = "https://github.com/TaleAxis/rules-engine.git", branch = "main" }
```

Для воспроизводимой сборки укажите конкретный коммит через `rev` вместо
`branch`. Публикация в реестре пока отключена.

```rust
use taleaxis_rules::MoveStep;

let (mut place, mut energy) = ("floor", 3);
let step = MoveStep { from: "floor", to: "wall", cost: 1 };
step.apply(&mut place, &mut energy).unwrap();
assert_eq!((place, energy), ("wall", 2));
```

При недостатке ресурса позиция и запас энергии сохраняются. Выбор маршрута
и расчёт его стоимости остаются у вызывающего кода.

## Разработка

Установите rustup. Команда `cargo test --locked --workspace` запускает
тесты из чистой копии. [Тестовые системы](crates/system/tests/fixtures)
с раундами по 6 и 12 секунд проверяют независимость двух кампаний.

Для полного набора проверок нужны mise и инструменты из `mise.toml`.
После просмотра конфигурации выполните `mise trust`, `mise install`
и `mise exec -- just check`. В CI проверка **Project checks** учитывает
результаты тестов Windows и macOS и выполняет общий набор проверок в Linux.
