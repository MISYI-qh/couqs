use couqs::analyze;

fn codes(src: &str) -> Vec<String> {
    analyze(src).0.iter().map(|e| e.code.clone()).collect()
}

fn clean(src: &str) {
    let c = codes(src);
    assert!(c.is_empty(), "expected no errors, got {:?}", c);
}

fn has(src: &str, code: &str) {
    let c = codes(src);
    assert!(c.iter().any(|x| x == code), "expected {} in {:?}", code, c);
}

#[test]
fn examples_are_clean() {
    clean(include_str!("../examples/hello.cqs"));
    clean(include_str!("../examples/vars.cqs"));
    clean(include_str!("../examples/func.cqs"));
    clean(include_str!("../examples/loop.cqs"));
}

#[test]
fn mixing_types_is_an_error() {
    has(include_str!("../examples/error.cqs"), "E033");
    has("';' (\n    { ?1 } { 1^ } /=\\ /print\\\n)\n", "E033");
}

#[test]
fn tabs_are_forbidden() {
    has("';' (\n\t{ \"a\" } /print\\\n)\n", "E001");
}

#[test]
fn trailing_spaces_are_forbidden() {
    has("';' (  \n    { \"a\" } /print\\\n)\n", "E002");
}

#[test]
fn file_must_start_with_marker() {
    has("( )\n", "E003");
}

#[test]
fn indentation_must_be_exact() {
    has("';' (\n  { \"a\" } /print\\\n)\n", "E004");
}

#[test]
fn unused_data_is_an_error() {
    has("';' (\n    { 5^ }\n)\n", "E060");
}

#[test]
fn names_are_locked_forever() {
    has("';' (\n    { 1^ } /`a<-\\\n    { 2^ } /`a<-\\\n)\n", "E040");
}

#[test]
fn lists_work() {
    clean("';' (\n    { 1^ 2^ 3^ } /list\\ /`nums<-\\\n    { `nums } { 0^ } /at\\ /print\\\n)\n");
}

#[test]
fn commands_need_their_data() {
    has("';' (\n    /print\\\n)\n", "E030");
}

#[test]
fn repeat_and_each_work() {
    clean(include_str!("../examples/repeat.cqs"));
}

#[test]
fn loop_names_cannot_hide_other_names() {
    has(
        "';' (\n    { 2^ } /repeat:`i\\ (\n        { 2^ } /repeat:`i\\ (\n        )\n    )\n)\n",
        "E043",
    );
}

#[test]
fn loop_names_exist_only_inside_the_loop() {
    has(
        "';' (\n    { 2^ } /repeat:`i\\ (\n    )\n    { `i } /print\\\n)\n",
        "E021",
    );
}

#[test]
fn repeat_needs_a_whole_number_and_each_needs_a_list() {
    has("';' (\n    { \"a\" } /repeat:`i\\ (\n    )\n)\n", "E032");
    has("';' (\n    { 5^ } /each:`x\\ (\n    )\n)\n", "E035");
}

#[test]
fn a_name_made_in_a_body_ends_with_it() {
    let inside = "';' (\n    { 2^ } /repeat:`i\\ (\n        { 1^ } /`z<-\\\n        { `z } /print\\\n    )\n)\n";
    clean(inside);
    has("';' (\n    { 2^ } /repeat:`i\\ (\n        { 1^ } /`z<-\\\n    )\n    { `z } /print\\\n)\n", "E021");
}

#[test]
fn a_body_name_is_free_again_after_every_kind_of_body() {
    clean("';' (\n    { ?1 } /if\\ (\n        { 1^ } /`a<-\\\n        { `a } /print\\\n    )\n    { 2^ } /`a<-\\\n    { `a } /print\\\n    { 2^ } /repeat:`i\\ (\n        { 1^ } /`b<-\\\n        { `b } /print\\\n    )\n    { 3^ } /`b<-\\\n    { `b } /print\\\n)\n");
}

#[test]
fn conversions_work() {
    clean(include_str!("../examples/convert.cqs"));
}

#[test]
fn a_boolean_cannot_become_a_number() {
    has("';' (\n    { ?1 } /as:int\\ /print\\\n)\n", "E057");
}

#[test]
fn a_list_cannot_be_converted() {
    has("';' (\n    { 1^ 2^ } /list\\ /as:text\\ /print\\\n)\n", "E057");
}

#[test]
fn text_and_list_operations_work() {
    clean(include_str!("../examples/text.cqs"));
}

#[test]
fn text_operations_check_their_types() {
    has("';' (\n    { 5^ } /len\\ /print\\\n)\n", "E032");
    has("';' (\n    { \"a\" } { \"b\" } { 1^ } /part\\ /print\\\n)\n", "E032");
    has("';' (\n    { \"a\" } { 1^ } /has\\ /print\\\n)\n", "E032");
    has("';' (\n    { 1^ 2^ } /list\\ { \"x\" } /add\\ /print\\\n)\n", "E033");
}

#[test]
fn library_commands_work() {
    clean(include_str!("../examples/math.cqs"));
    clean(include_str!("../examples/world.cqs"));
}

#[test]
fn library_commands_check_their_types() {
    has("';' (\n    { 4^ } /sqrt\\ /print\\\n)\n", "E032");
    has("';' (\n    { \"a\" } /abs\\ /print\\\n)\n", "E032");
    has("';' (\n    { 1^ } /time.now\\ /print\\\n)\n", "E031");
    has("';' (\n    { 1^ } { 2.0^^ } /max\\ /print\\\n)\n", "E033");
    has("';' (\n    { 1^ } /file.read\\ /print\\\n)\n", "E032");
}

#[test]
fn fold_works() {
    clean(include_str!("../examples/fold.cqs"));
}

#[test]
fn fold_checks_its_list_and_its_result() {
    has("';' (\n    { 5^ } { 0^ } /fold:`a:`x\\ (\n        { `a } { 0^ } /out\\\n    ) /print\\\n)\n", "E035");
    has("';' (\n    { 1^ 2^ } /list\\ { 0^ } /fold:`a:`x\\ (\n        { \"t\" } { \"\" } /out\\\n    ) /print\\\n)\n", "E056");
    has("';' (\n    { 1^ 2^ } /list\\ { 0^ } /fold:`a:`x\\ (\n        { `a } /print\\\n    ) /print\\\n)\n", "E058");
}

#[test]
fn fold_names_exist_only_inside_the_fold() {
    has("';' (\n    { 1^ 2^ } /list\\ { 0^ } /fold:`a:`x\\ (\n        { `a } { `x } /+\\\n        { 0^ } /out\\\n    ) /print\\\n    { `a } /print\\\n)\n", "E021");
}

#[test]
fn ranges_and_list_parameters_work() {
    clean(include_str!("../examples/sumrange.cqs"));
}

#[test]
fn list_examples_are_only_types() {
    has("';' (\n    { [0^] } /print\\\n)\n", "E059");
}

#[test]
fn range_needs_whole_numbers() {
    has("';' (\n    { 1^ } { 2.0^^ } /range\\ /print\\\n)\n", "E032");
}
