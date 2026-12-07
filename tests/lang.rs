use app::support::Locale;
use app::support::lang::{invalid_input, summary, translate};
use laravel::validation::InvalidInput;

fn spanish(text: &str) -> String {
    translate(Locale::Es, text)
}

#[test]
fn english_is_left_as_written() {
    assert_eq!(translate(Locale::En, "Post saved."), "Post saved.");
    assert!(
        invalid_input(
            Locale::En,
            &InvalidInput::new().with("title", "The title field is required.")
        )
        .is_none()
    );
}

#[test]
fn phrases_are_looked_up_by_their_english_text() {
    assert_eq!(spanish("Post saved."), "Entrada guardada.");
    assert_eq!(spanish("Nobody translated this."), "Nobody translated this.");
}

#[test]
fn validation_messages_are_rebuilt_from_their_template() {
    assert_eq!(
        spanish("The title field is required."),
        "El campo título es obligatorio."
    );
    assert_eq!(
        spanish("The site title field must not be greater than 100 characters."),
        "El campo título del sitio no debe tener más de 100 caracteres."
    );
    assert_eq!(
        spanish("The parent id field is required when kind is page."),
        "El campo elemento superior es obligatorio cuando tipo es page."
    );
    assert_eq!(
        spanish("A post can hold at most 500 blocks."),
        "Una entrada puede tener como máximo 500 bloques."
    );
}

#[test]
fn the_most_specific_template_wins() {
    assert_eq!(
        spanish("The password field must be at least 8 characters."),
        "El campo contraseña debe tener al menos 8 caracteres."
    );
    assert_eq!(
        spanish("The posts per page field must be at least 1."),
        "El campo entradas por página debe ser al menos 1."
    );
    assert_eq!(
        spanish("The published at field must be a date after or equal to 2026-01-01."),
        "El campo fecha de publicación debe ser una fecha posterior o igual a 2026-01-01."
    );
}

#[test]
fn field_names_fall_back_to_their_last_segment_and_then_to_english() {
    assert_eq!(
        spanish("The items.0.label field is required."),
        "El campo texto es obligatorio."
    );
    assert_eq!(
        spanish("The shoe size field is required."),
        "El campo shoe size es obligatorio."
    );
}

#[test]
fn every_message_of_every_field_is_translated() {
    let invalid = InvalidInput::new()
        .with("title", "The title field is required.")
        .with("slug", "That slug is already in use.")
        .with("slug", "The slug must contain letters or numbers.");

    let translated = invalid_input(Locale::Es, &invalid).unwrap();

    assert_eq!(translated.errors()["title"], ["El campo título es obligatorio."]);
    assert_eq!(
        translated.errors()["slug"],
        ["Ese slug ya está en uso.", "El slug debe contener letras o números."]
    );
    assert_eq!(
        summary(Locale::Es, &translated),
        "El campo título es obligatorio. (y 2 errores más)"
    );
    assert_eq!(
        summary(Locale::Es, &InvalidInput::new()),
        "Los datos proporcionados no son válidos."
    );
}
