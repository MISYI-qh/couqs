// couqs syntax colors for Acode (Ace editor mode).
(function () {
  const pluginId = 'com.misyi.couqs';
  const NAME = '`[a-z][a-z0-9_]*';

  function defineMode() {
    ace.define(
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
              { token: [open, 'variable', 'keyword.operator', open], regex: '(/)(' + NAME + ')(<-)(\\\\)' },
              { token: [open, 'entity.name.function', open], regex: '(/)(' + NAME + ')(\\\\)' },
              { token: [open, 'keyword.control', open], regex: '(/)(if|loop|drop|out)(\\\\)' },
              { token: [open, 'support.function', open], regex: '(/)(print|nl|read|list|at)(\\\\)' },
              { token: [open, 'keyword.operator', open], regex: '(/)(\\+|-|\\*|%|=|>>|<<|!)(\\\\)' },
              { token: 'invalid', regex: '/[^\\s\\\\]*\\\\' },
              { token: 'constant.numeric', regex: '-?\\d+\\.\\d+\\^\\^' },
              { token: 'constant.numeric', regex: '-?\\d+\\^(?!\\^)' },
              { token: 'invalid', regex: '-?\\d+(?:\\.\\d+)?\\^{0,2}' },
              { token: 'constant.language.boolean', regex: '\\?[01]' },
              { token: 'variable', regex: NAME },
              { token: 'paren.lparen', regex: '[({]' },
              { token: 'paren.rparen', regex: '[)}]' },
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

    ace.define(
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

  class CouqsPlugin {
    async init() {
      defineMode();
      const { addMode } = acode.require('aceModes');
      addMode('couqs', ['cqs'], 'couqs');
    }

    async destroy() {
      const { removeMode } = acode.require('aceModes');
      removeMode('couqs');
    }
  }

  if (window.acode) {
    const plugin = new CouqsPlugin();
    acode.setPluginInit(pluginId, async function () {
      await plugin.init();
    });
    acode.setPluginUnmount(pluginId, function () {
      plugin.destroy();
    });
  }
})();
