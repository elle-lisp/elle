(elle/epoch 20)
# audited: 2026-11-30
# Runs a leek test file case by case, and exits 0 where the file ends and every case passes.
# tools/cases/overview.md
#
#   elle tools/cases/main.lisp FILE [LIMIT]
#
# `make leek-cases` runs this from the repository root. The import names the
# file beside this one.

(def cases ((import "./cases")))
(def r (cases:run (sys/args)))
(print (get r :stdout))
(eprint (get r :stderr))
(sys/exit (get r :exit))
