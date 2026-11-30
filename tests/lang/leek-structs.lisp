(elle/epoch 19)
# audited: 2026-11-29
# Leek holds the struct the native struct makes: a region whose items are each key and each value, read through its copy.
# src/leek/natives.md
#
# The counter-factuals: a leek that stopped at a fresh struct would run none
# of these units. A leek that held a struct as a leaf, with no item, would
# draw :unreached for x in `keyed` at the write over the register that held x.
# A leek with no copy of a struct would stop the Has of `keyed` and the call
# of `array` in `boxed` with :no-rule, and a copy that kept no item would
# answer that the struct of `keyed` lacks :k. A leek that took a struct's
# string key for the argument it came from would run past the call that
# makes it.

(include-file "leek/helpers.lisp")

(expect-run (leek [(keyed :k)]) true []
            "a struct holds the key it was made with")
(expect-run (leek [(keyed :j)]) false [] "a struct lacks any other key")

(expect-run (leek [boxed]) true []
            "a struct read back out of an array is itself")

# struct copies a string key into its own value, so the struct holds a second
# heap value.
(expect-stop (stop-of [(template-of 0 "k")  # 0  region 0
                       (const-of 1 7)  # 1
                       (native-of 2 "struct")  # 2
                       (call-of 3 2 [0 1])] 3)  # 3
             :no-rule :call [nil 3] "struct" "a struct of a string key")

(println "leek-structs: ok")
