(elle/epoch 19)
# audited: 2026-11-29
# Lands a pull request: rebuilds it on main, runs QA, pushes it and queues it, or refuses it and says why.
# tools/land/overview.md
#
#   elle tools/land/main.lisp [--root DIR] [--remote NAME] [--gh PROGRAM]
#                             [--poll SECONDS] [--watch] [--stack] N
#
# `make land PR=N` runs this from the repository root. The import names the
# file beside this one.

(def land ((import "./land")))
(sys/exit (land:main (->array (sys/args))))
