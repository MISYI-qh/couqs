// couqs syntax colors for Acode.
//
//  - Acode 1.13 and newer use CodeMirror 6: the language is registered with
//    acode.require('editorLanguages') and built with StreamLanguage.
//  - Older Acode versions use the Ace editor: the mode is defined with the Ace
//    loader (ace.define, or acode.define / define when ace.define is missing).
//
// The right path is picked at run time, so one plugin works on both.
(function () {
  var pluginId = 'com.misyi.couqs';
  var NAME = '`[a-z][a-z0-9_]*';

  // The couqs logo as the file icon of .cqs files. Acode only hands out the
  // fileIcons API while the main script is loading, so it is taken here.
  var Q_ICON = 'data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCA1NjUgNTIwIiByb2xlPSJpbWciIGFyaWEtbGFiZWw9ImNvdXFzIj48cGF0aCBmaWxsPSJjdXJyZW50Q29sb3IiIGZpbGwtcnVsZT0iZXZlbm9kZCIgZD0iTTI2Ny4wLDQ5OS40QzIzNS4xLDQ5Ny4yIDIwMC4yLDQ4OC4yIDE3NC4yLDQ3NS41Qzk4LjYsNDM4LjcgNDYuNCwzNjguNiAzMy41LDI4Ni41QzI5LjcsMjYyLjYgMzAuNiwyMjMuNyAzNS41LDIwMC41QzQ2LjMsMTQ4LjkgNzQuMiwxMDAuMSAxMTIuNCw2NS44QzE1Ny43LDI1LjEgMjExLjcsMy4xIDI3My4wLDAuNEMzNDMuNCwtMi43IDQxMy40LDI0LjggNDYyLjEsNzQuNkM0ODcuMywxMDAuNSA1MDMuMSwxMjQuNyA1MTcuMywxNTkuMEM1MjguMywxODUuNyA1MzQuMCwyMTYuNyA1MzQuMCwyNDkuOUM1MzQuMCwyNzcuNyA1MzAuNCwzMDAuOCA1MjIuMSwzMjUuOUM1MTYuMiwzNDMuOSA1MDUuNSwzNjcuNSA1MDMuNCwzNjcuNUM1MDIuOSwzNjcuNSA0OTAuNiwzNTUuMSA0NzYuMSwzNDAuMEM0NjEuNiwzMjQuOSA0NDQuMSwzMDYuOCA0MzcuMywyOTkuOUw0MjQuOSwyODcuMkw0MjYuNCwyODAuOUM0MzMuNCwyNTAuNCA0MjkuNiwyMTUuOCA0MTYuMCwxODcuM0MzOTkuNywxNTMuMCAzNjkuNSwxMjUuOCAzMzMuOSwxMTMuMkMzMTYuMiwxMDcuMCAzMDYuOCwxMDUuNSAyODMuMCwxMDUuNUMyNjYuMCwxMDUuNSAyNTkuNywxMDUuOSAyNTMuMCwxMDcuM0MyMDEuOSwxMTguMiAxNjIuOSwxNTAuOSAxNDQuMSwxOTguN0MxNDEuMywyMDUuOCAxMzcuNCwyMjEuOCAxMzYuMSwyMzEuM0MxMzMuMSwyNTMuMyAxMzYuNiwyODEuNyAxNDUuMCwzMDIuN0MxNTIuOCwzMjIuMSAxNjIuMywzMzYuNCAxNzcuOSwzNTIuMUMxOTkuMywzNzMuNCAyMjMuMiwzODYuNCAyNTMuMCwzOTIuN0MyNjIuMiwzOTQuNiAyOTQuMiwzOTUuMyAzMDUuMCwzOTMuN0wzMTAuNSwzOTIuOUwzMzIuMCw0MTUuMkMzNDMuNyw0MjcuNSAzNjEuNyw0NDYuMCAzNzEuOCw0NTYuNEwzOTAuMiw0NzUuM0wzODYuNyw0NzcuMkMzNzYuMyw0ODIuNSAzNTAuMyw0OTEuMSAzMzUuNyw0OTQuMEMzMTUuMCw0OTguMiAyODQuNCw1MDAuNiAyNjcuMCw0OTkuNFpNNDQxLjIsNDgzLjVDNDMzLjIsNDc1LjIgNDIxLjYsNDYzLjMgNDE1LjUsNDU3LjBDNDA5LjQsNDUwLjcgMzk3LjcsNDM4LjUgMzg5LjUsNDMwLjBDMzgxLjIsNDIxLjUgMzY0LjgsNDA0LjQgMzUzLjAsMzkyLjBDMzQxLjIsMzc5LjYgMzIzLjIsMzYxLjAgMzEzLjAsMzUwLjdDMzAyLjgsMzQwLjMgMjk0LjQsMzMxLjMgMjk0LjIsMzMwLjZDMjk0LjAsMzI5LjkgMjk1LjYsMzI3LjggMjk3LjcsMzI2LjBDMzAxLjAsMzIzLjIgMzE1LjAsMzA5LjggMzUzLjMsMjczLjBMMzYxLjEsMjY1LjVMMzczLjMsMjc4LjBDMzc5LjksMjg0LjkgMzkxLjksMjk3LjIgNDAwLjAsMzA1LjVDNDA4LjAsMzEzLjggNDE5LjcsMzI1LjkgNDI2LjAsMzMyLjVDNDMyLjMsMzM5LjEgNDQyLjYsMzQ5LjkgNDQ5LjAsMzU2LjVDNDU1LjQsMzYzLjEgNDcwLjcsMzc5LjEgNDgzLjAsMzkyLjBDNTA5LjksNDIwLjIgNTI2LjMsNDM3LjIgNTMwLjgsNDQxLjNMNTM0LjAsNDQ0LjNMNTM0LjAsNDcxLjJMNTM0LjAsNDk4LjBMNTIwLjgsNDk4LjFDNTEzLjUsNDk4LjEgNDk1LjksNDk4LjMgNDgxLjcsNDk4LjNMNDU1LjksNDk4LjVMNDQxLjIsNDgzLjVaIi8+PC9zdmc+';
  var fileIcons = null;
  try { fileIcons = acode.require('fileIcons'); } catch (e) { fileIcons = null; }
  var iconHandle = null;

  function registerFileIcon() {
    if (!fileIcons || typeof fileIcons.register !== 'function') return;
    try {
      iconHandle = fileIcons.register({
        id: 'couqs',
        name: 'couqs',
        icons: { couqs: { src: Q_ICON, monochrome: true } },
        fileExtensions: { cqs: 'couqs' }
      });
    } catch (e) {
      console.error('couqs file icon: ' + (e && e.message ? e.message : e));
    }
  }

  // ------------------------------------------------------------------
  // CodeMirror 6 (Acode 1.13+)
  // ------------------------------------------------------------------
  var CONTROL = /^(if|loop|drop|out)$/;
  var BUILTIN = /^(print|nl|read|list|at|as:int|as:dec|as:text|len|part|has|up|low|trim|split|join|add|abs|pow|sqrt|min|max|time\.now|time\.sleep|random\.int|file\.read|file\.write|range|skip:to|file\\.each:`[a-z0-9_]+|file\\.carry:`[a-z0-9_]+(>`[a-z0-9_]+)?|while\\.carry(>`[a-z0-9_]+)?|next|carry:`[a-z0-9_]+(>`[a-z0-9_]+)?|join\\.file|both|any|quote|line|pick|else|give|gives|none|shape|kinds|match|make:`[a-z0-9_.]+|get:`[a-z0-9_]+|`[a-z0-9_]+:`[a-z0-9_]+)$/;
  var OPERATOR = /^(\+|-|\*|%|=|>>|<<|!)$/;

  function classifyCommand(text) {
    var n = text.slice(1, -1);
    if (n.indexOf('def:') === 0 || n.indexOf('repeat:') === 0 || n.indexOf('each:') === 0 || n.indexOf('fold:') === 0 || CONTROL.test(n)) return 'cqsControl';
    if (BUILTIN.test(n)) return 'cqsBuiltin';
    if (OPERATOR.test(n)) return 'cqsOperator';
    if (/^`[a-z][a-z0-9_]*<-$/.test(n)) return 'cqsStore';
    if (/^`[a-z][a-z0-9_]*$/.test(n)) return 'cqsCall';
    return 'cqsUnknown';
  }

  function createStreamSpec() {
    return {
      name: 'couqs',
      startState: function () { return { comment: false }; },
      token: function (stream, state) {
        if (state.comment) {
          while (!stream.eol()) {
            if (stream.match("'#'")) { state.comment = false; return 'cqsComment'; }
            stream.next();
          }
          return 'cqsComment';
        }
        if (stream.match(/^ +$/)) return 'cqsInvalid';
        if (stream.eatSpace()) return null;
        if (stream.match("'#'")) { state.comment = true; return 'cqsComment'; }
        if (stream.match("';'")) return 'cqsStart';
        if (stream.match(/^"[^"]*"/)) return 'cqsString';
        if (stream.match(/^"[^"]*$/)) return 'cqsInvalid';
        var m = stream.match(/^\/[^\s\\]+\\/);
        if (m) return classifyCommand(m[0]);
        if (stream.match(/^-?\d+\.\d+\^\^/)) return 'cqsNumber';
        if (stream.match(/^-?\d+\^(?!\^)/)) return 'cqsNumber';
        if (stream.match(/^-?\d+(?:\.\d+)?\^{0,2}/)) return 'cqsInvalid';
        if (stream.match(/^\?[01]/)) return 'cqsBool';
        if (stream.match(/^`[a-z][a-z0-9_]*/)) return 'cqsName';
        if (stream.match(/^[(){}\[\]]/)) return 'cqsBracket';
        if (stream.match(/^\t/)) return 'cqsInvalid';
        stream.next();
        return 'cqsInvalid';
      },
      languageData: { commentTokens: { block: { open: "'#'", close: "'#'" } } }
    };
  }

  function buildLanguageSupport() {
    var lang = acode.require('@codemirror/language');
    var t = acode.require('@lezer/highlight').tags;
    var spec = createStreamSpec();
    spec.tokenTable = {
      cqsComment: t.comment,
      cqsStart: t.controlKeyword,
      cqsControl: t.controlKeyword,
      cqsBuiltin: t.function(t.variableName),
      cqsOperator: t.operator,
      cqsStore: t.definition(t.variableName),
      cqsCall: t.function(t.variableName),
      cqsUnknown: t.invalid,
      cqsString: t.string,
      cqsNumber: t.number,
      cqsBool: t.bool,
      cqsName: t.variableName,
      cqsBracket: t.bracket,
      cqsInvalid: t.invalid
    };
    return new lang.LanguageSupport(lang.StreamLanguage.define(spec));
  }

  // ------------------------------------------------------------------
  // Ace (older Acode versions)
  // ------------------------------------------------------------------
  function amdDefine() {
    var args = Array.prototype.slice.call(arguments);
    if (typeof ace !== 'undefined' && ace && typeof ace.define === 'function') {
      return ace.define.apply(ace, args);
    }
    if (typeof acode !== 'undefined' && acode && typeof acode.define === 'function') {
      return acode.define.apply(acode, args);
    }
    if (typeof define === 'function') {
      return define.apply(null, args);
    }
    throw new Error('couqs: no Ace module loader found');
  }

  function defineAceMode() {
    amdDefine(
      'ace/mode/couqs_highlight_rules',
      ['require', 'exports', 'module', 'ace/lib/oop', 'ace/mode/text_highlight_rules'],
      function (require, exports) {
        var oop = require('ace/lib/oop');
        var TextHighlightRules = require('ace/mode/text_highlight_rules').TextHighlightRules;

        var CouqsHighlightRules = function () {
          var open = 'punctuation.operator';
          this.$rules = {
            start: [
              { token: 'comment', regex: "'#'", next: 'comment' },
              { token: 'keyword.control', regex: "';'" },
              { token: 'string', regex: '"[^"]*"' },
              { token: [open, 'keyword.control', 'entity.name.function', open], regex: '(/)(def:)(' + NAME + ')(\\\\)' },
              { token: [open, 'keyword.control', 'variable', open, 'variable', open], regex: '(/)(fold:)(' + NAME + ')(:)(' + NAME + ')(\\\\)' },
              { token: [open, 'keyword.control', 'variable', open], regex: '(/)(repeat:|each:)(' + NAME + ')(\\\\)' },
              { token: [open, 'variable', 'keyword.operator', open], regex: '(/)(' + NAME + ')(<-)(\\\\)' },
              { token: [open, 'entity.name.function', open], regex: '(/)(' + NAME + ')(\\\\)' },
              { token: [open, 'keyword.control', open], regex: '(/)(if|loop|drop|out)(\\\\)' },
              { token: [open, 'support.function', open], regex: '(/)(print|nl|read|list|at|as:int|as:dec|as:text|len|part|has|up|low|trim|split|join|add|abs|pow|sqrt|min|max|time\\.now|time\\.sleep|random\\.int|file\\.read|file\\.write|range|skip:to|file\\.each:`[a-z0-9_]+|file\\.carry:`[a-z0-9_]+(>`[a-z0-9_]+)?|while\\.carry(>`[a-z0-9_]+)?|next|carry:`[a-z0-9_]+(>`[a-z0-9_]+)?|join\\.file|both|any|quote|line|pick|else|give|gives|none|shape|kinds|match|make:`[a-z0-9_.]+|get:`[a-z0-9_]+|`[a-z0-9_]+:`[a-z0-9_]+)(\\\\)' },
              { token: [open, 'keyword.operator', open], regex: '(/)(\\+|-|\\*|%|=|>>|<<|!)(\\\\)' },
              { token: 'invalid', regex: '/[^\\s\\\\]*\\\\' },
              { token: 'constant.numeric', regex: '-?\\d+\\.\\d+\\^\\^' },
              { token: 'constant.numeric', regex: '-?\\d+\\^(?!\\^)' },
              { token: 'invalid', regex: '-?\\d+(?:\\.\\d+)?\\^{0,2}' },
              { token: 'constant.language.boolean', regex: '\\?[01]' },
              { token: 'variable', regex: NAME },
              { token: 'paren.lparen', regex: '[({\\[]' },
              { token: 'paren.rparen', regex: '[)}\\]]' },
              { token: 'invalid', regex: '\\t' },
              { token: 'invalid', regex: ' +$' }
            ],
            comment: [
              { token: 'comment', regex: "'#'", next: 'start' },
              { defaultToken: 'comment' }
            ]
          };
          this.normalizeRules();
        };
        oop.inherits(CouqsHighlightRules, TextHighlightRules);
        exports.CouqsHighlightRules = CouqsHighlightRules;
      }
    );

    amdDefine(
      'ace/mode/couqs',
      ['require', 'exports', 'module', 'ace/lib/oop', 'ace/mode/text', 'ace/mode/couqs_highlight_rules'],
      function (require, exports) {
        var oop = require('ace/lib/oop');
        var TextMode = require('ace/mode/text').Mode;
        var Rules = require('ace/mode/couqs_highlight_rules').CouqsHighlightRules;

        var Mode = function () {
          this.HighlightRules = Rules;
        };
        oop.inherits(Mode, TextMode);
        (function () {
          this.blockComment = { start: "'#'", end: "'#'" };
          this.$id = 'ace/mode/couqs';
        }).call(Mode.prototype);
        exports.Mode = Mode;
      }
    );
  }

  // ------------------------------------------------------------------
  // plugin
  // ------------------------------------------------------------------
  function notify(msg) {
    try { acode.require('toast')(msg, 4000); } catch (e) { console.error(msg); }
  }

  function requireOrNull(name) {
    try { return acode.require(name) || null; } catch (e) { return null; }
  }

  class CouqsPlugin {
    async init() {
      registerFileIcon();
      var editorLanguages = requireOrNull('editorLanguages');
      if (editorLanguages && typeof editorLanguages.register === 'function') {
        // Acode 1.13+ (CodeMirror 6)
        this.mode = 'cm';
        editorLanguages.register('couqs', ['cqs'], 'couqs', function () {
          return buildLanguageSupport();
        });
        return;
      }
      // older Acode (Ace)
      this.mode = 'ace';
      defineAceMode();
      acode.require('aceModes').addMode('couqs', ['cqs'], 'couqs');
    }

    async destroy() {
      if (iconHandle) { try { iconHandle.dispose(); } catch (e) {} iconHandle = null; }
      if (this.mode === 'cm') {
        var editorLanguages = requireOrNull('editorLanguages');
        if (editorLanguages) editorLanguages.unregister('couqs');
      } else {
        var aceModes = requireOrNull('aceModes');
        if (aceModes) aceModes.removeMode('couqs');
      }
    }
  }

  if (window.acode) {
    var plugin = new CouqsPlugin();
    acode.setPluginInit(pluginId, async function () {
      try {
        await plugin.init();
      } catch (e) {
        notify('couqs plugin: ' + (e && e.message ? e.message : e));
      }
    });
    acode.setPluginUnmount(pluginId, function () {
      plugin.destroy();
    });
  }
})();
