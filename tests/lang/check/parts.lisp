(elle/epoch 22)
; audited: 2026-12-25
; Binds each submodule of std/check, made and passed on as check.lisp makes and passes them.
; docs/stdlib/check/overview.md
; tests/lang/overview.md

(def errors ((import "std/check/errors")))
(def source ((import "std/check/source") :errors errors))
(def form ((import "std/check/form") :source source))
(def random ((import "std/check/random") :source source))
(def walk ((import "std/check/walk") :form form))
(def case ((import "std/check/case")))
(def slots ((import "std/check/slots")))
(def pairs
  ((import "std/check/pairs") :source source :random random :case case
                              :slots slots))
(def reflect
  ((import "std/check/reflect") :errors errors :source source :case case))
(def back ((import "std/check/back") :errors errors :reflect reflect))
(def gen
  ((import "std/check/gen") :errors errors :source source :reflect reflect
                            :back back))
(def data
  ((import "std/check/data") :errors errors :gen gen :reflect reflect :back back))
(def float
  ((import "std/check/float") :errors errors :gen gen :reflect reflect
                              :back back))
(def cluster ((import "std/check/cluster")))
(def text
  ((import "std/check/text") :errors errors :cluster cluster :reflect reflect))
(def value
  ((import "std/check/value") :errors errors :gen gen :data data :float float
                              :text text))
(def pace ((import "std/check/pace")))
(def edits ((import "std/check/edits") :form form :source source))
(def shrink
  ((import "std/check/shrink") :form form :source source :case case :edits edits
                               :pace pace))
(def explain
  ((import "std/check/explain") :source source :random random :case case
                                :pace pace))
(def settings ((import "std/check/settings")))
(def options
  ((import "std/check/options") :errors errors :reflect reflect
                                :settings settings))
(def store ((import "std/check/store") :settings settings))
(def classes ((import "std/check/classes") :errors errors))
(def search
  ((import "std/check/search") :source source :case case :classes classes
                               :pace pace))
(def run
  ((import "std/check/run") :errors errors :settings settings :options options
                            :store store :source source :random random
                            :walk walk :pairs pairs :case case :search search
                            :shrink shrink :explain explain :pace pace))
