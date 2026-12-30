(comment) @comment
(start) @keyword
(text) @string
(integer) @number
(float) @number
(boolean) @constant.builtin
(name) @variable

((command_name) @keyword
  (#match? @keyword "^/(if|loop|drop|out)\\\\$"))

((command_name) @keyword
  (#match? @keyword "^/(def|repeat|each|fold):"))

((command_name) @function.builtin
  (#match? @function.builtin "^/(print|nl|read|list|at|as:int|as:dec|as:text|len|part|has|up|low|trim|split|join|add|abs|pow|sqrt|min|max|time\\.now|time\\.sleep|random\\.int|file\\.read|file\\.write|range|skip:to|file\\.each:`[a-z0-9_]+|file\\.carry:`[a-z0-9_]+(>`[a-z0-9_]+)?|while\\.carry(>`[a-z0-9_]+)?|next|carry:`[a-z0-9_]+(>`[a-z0-9_]+)?|join\\.file|both|any|quote|line|pick|else|give|gives|none|shape|kinds|match|make:`[a-z0-9_.]+|get:`[a-z0-9_]+|`[a-z0-9_]+:`[a-z0-9_]+)\\\\$"))

((command_name) @operator
  (#match? @operator "^/([-+*%=!]|>>|<<)\\\\$"))

((command_name) @function
  (#match? @function "^/`[a-z][a-z0-9_]*\\\\$"))

((command_name) @variable
  (#match? @variable "^/`[a-z][a-z0-9_]*<-\\\\$"))

["(" ")" "{" "}" "[" "]"] @punctuation.bracket
