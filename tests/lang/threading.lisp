(elle/epoch 19)
# audited: 2026-11-28
# -> threads a value in as each step's first argument, and ->> as its last.
# docs/functions.md
#
# The counter-factual: every step below is `-`, which does not commute. A ->
# that threaded last, or a ->> that threaded first, gives a different answer.
# A test written with `+` passes either way.

(assert (= (-> 42) 42) "-> of a value alone is the value")
(assert (= (->> 42) 42) "->> of a value alone is the value")

(assert (= (-> 10
               (- 3)) 7) "-> makes the value the first argument")
(assert (= (->> 10
                (- 3)) -7) "->> makes the value the last argument")

(assert (= (-> 10
               (- 3)
               (- 2)) 5) "-> threads each result into the next step")
(assert (= (->> 10
                (- 3)
                (- 2)) 9) "->> threads each result into the next step")

(assert (= (-> -5
               abs) 5) "-> calls a bare symbol step with the value")

# A step that is no call is called with the value, as a bare symbol is. The
# counter-factual: a quote reads as the list (quote f), so a test of the
# step's shape alone threads the value into the quote.
(assert (= (expand-macro '(-> 1
                              'f)) '('f 1)) "-> calls a quoted step")
(assert (= (expand-macro '(->> 1
                               'f)) '('f 1)) "->> calls a quoted step")
(assert (= (expand-macro '(-> 1
                              ())) '(() 1)) "-> calls an empty list step")

(defn distance-to-ten [x]
  (->> x
       (- 10)))
(assert (= (distance-to-ten 3) 7) "->> expands around a function's parameter")
