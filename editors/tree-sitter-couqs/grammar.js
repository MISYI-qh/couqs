// tree-sitter grammar for couqs (.cqs)
module.exports = grammar({
  name: 'couqs',

  extras: $ => [/\s+/, $.comment],

  rules: {
    source_file: $ => seq($.start, $.body),

    start: $ => "';'",

    comment: $ => token(seq("'#'", repeat(choice(/[^']/, /'[^#]/, /'#[^']/)), "'#'")),

    body: $ => seq('(', repeat($._item), ')'),

    _item: $ => choice($.data, $.command),

    data: $ => seq('{', optional(choice(repeat1($._atom), repeat1($._item))), '}'),

    command: $ => seq($.command_name, optional($.body)),

    command_name: $ => /\/[^\s\\]+\\/,

    _atom: $ => choice($.float, $.integer, $.text, $.boolean, $.name, $.list_example),

    list_example: $ => seq('[', choice($._atom, $.command_name), ']'),

    float: $ => /-?\d+\.\d+\^\^/,
    integer: $ => /-?\d+\^/,
    text: $ => /"[^"\n]*"/,
    boolean: $ => /\?[01]/,
    name: $ => /`[a-z][a-z0-9_]*/,
  },
});
