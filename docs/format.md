# Formatting

<!-- audited: 2026-12-05 -->

`string/format` fills the placeholders of a template with values, by position or by name.

A template takes its arguments in order or by keyword, and one template
cannot do both.

```lisp
(assert (= (string/format "{} + {} = {}" 1 2 3) "1 + 2 = 3")
        "a positional template takes its arguments in order")
(assert (= (string/format "{name} is {age}" :name "Alice" :age 30)
           "Alice is 30")
        "a named template takes a keyword and a value per name")
(assert (= (string/format "literal {{braces}}") "literal {braces}")
        "a doubled brace outside a placeholder stands for one brace")
(assert (= (string/format "{} at {}" :io [:a 1]) "io at [a 1]")
        "a value that is not a number or a string renders as string renders it")
```

A positional template takes one argument per placeholder, so a template with
no placeholder takes none. In a named template, every placeholder's name needs
a key, and every key needs a placeholder.

A placeholder is `{name:spec}`, and either half may be absent. A spec is
`[[fill]align][width][.precision][type]`:

| Part | Meaning |
|------|---------|
| align | `<` left, `>` right, `^` center. A number aligns right by default, and any other value left |
| fill | The character before the align character. The default is a space |
| width | The least number of characters. A `0` before the width fills with zeros after the sign, and aligns right |
| precision | The decimal places of a number under `f` or `e`, or of a float with no type. The most characters of a value that is not a number |
| type | `d` decimal, `x` and `X` hex, `o` octal, `b` binary, `f` fixed point, `e` scientific, `s` string |

A float under `d`, `x`, `X`, `o` or `b` loses its fraction. A string, or any
value that is not a number, takes no type but `s`, and a number takes every
type but `s`. The `0` before a width keeps a minus sign in front of the zeros.
A fill with an align character pads the whole number, sign and all.

```lisp
(assert (= (string/format "{:.2f}" 3.14159) "3.14") "two decimal places")
(assert (= (string/format "{:>4}|{:<4}|{:^6}|" "ab" 1 "ab") "  ab|1   |  ab  |")
        "align right, left and center")
(assert (= (string/format "{:*^10}" "hi") "****hi****") "a fill character")
(assert (= (string/format "{:05d} {:08.2f}" -3 -3.14159) "-0003 -0003.14")
        "a zero fill goes after the sign")
(assert (= (string/format "{:0>5}" -3) "000-3") "a fill pads in front of the sign")
(assert (= (string/format "{:05d}" 42) "00042") "a zero fill")
(assert (= (string/format "{:x} {:X} {:o} {:b}" 255 255 8 5) "ff FF 10 101")
        "the integer bases")
(assert (= (string/format "{:e} {:f} {:d}" 1234.5 3 3.7) "1.2345e3 3.0 3")
        "a type converts between an integer and a float")
(assert (= (string/format "{:.2}" "hello") "he") "a string's precision")
```

Every failure emits a `format-error`, but for two `type-error`s: a template
that is not a string, and a key that is not a keyword.

```lisp
(defn format-failure [& args]
  (get (last (protect (string/format ...args))) :error))
(assert (= (format-failure 1) :type-error) "the template is not a string")
(assert (= (format-failure "{a}" "a" 1) :type-error) "a key is not a keyword")
(assert (= (format-failure "{} {a}" 1 :a 2) :format-error)
        "the template mixes the two kinds of placeholder")
(assert (= (format-failure "{} {}" 1) :format-error)
        "too few positional arguments")
(assert (= (format-failure "hi" 1) :format-error)
        "an argument for a template with no placeholder")
(assert (= (format-failure "{a}" :a 1 :b 2) :format-error)
        "a key no placeholder names")
(assert (= (format-failure "{" ) :format-error) "an unmatched brace")
(assert (= (format-failure "{:*10}" 1) :format-error)
        "a fill with no align character")
(assert (= (format-failure "{:d}" "s") :format-error) "a string under d")
```

---

## See also

- [strings.md](strings.md) — the text a template and its values are made of
