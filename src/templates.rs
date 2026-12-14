pub const SKELETON_TEMPLATE: &str = "\
[КОНТЕКСТ]
Где происходит сцена, кто рядом и какая атмосфера?

[ЗАДАЧА]
Что должен сделать игрок или что здесь должно случиться?

[РЕПЛИКИ]
— Персонаж: ...
— Игрок: ...

[ИСХОД]
К чему ведёт сцена (награда, выбор, зацепка)?
";

pub fn insert_skeleton(content: &mut String) {
    if !content.is_empty() && !content.ends_with('\n') {
        content.push_str("\n\n");
    } else if !content.is_empty() && !content.ends_with("\n\n") {
        content.push('\n');
    }
    content.push_str(SKELETON_TEMPLATE);
}
