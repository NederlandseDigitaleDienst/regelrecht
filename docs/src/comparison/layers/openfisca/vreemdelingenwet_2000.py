"""Vreemdelingenwet 2000, articles 14 and 69.

Article 14: the minister decides on an application for a residence permit.
Article 69: in deviation from article 6:7 of the Algemene wet bestuursrecht,
the period for an objection or an appeal is four weeks.
"""

from numpy import full, where
from openfisca_core.periods import DateUnit
from openfisca_core.reforms import Reform
from openfisca_core.variables import Variable

import algemene_wet_bestuursrecht as awb
from stelsel import Persoon


class besluit_onder_vreemdelingenwet(Variable):
    value_type = bool
    entity = Persoon
    definition_period = DateUnit.YEAR
    label = "The decision for this person is one under the Vreemdelingenwet 2000"


class minister_is_bevoegd(Variable):
    value_type = bool
    entity = Persoon
    definition_period = DateUnit.YEAR
    label = "Article 14"

    def formula(persoon, period, parameters):
        return full(persoon.count, True)


class bezwaartermijn_weken(awb.bezwaartermijn_weken):
    label = "Bezwaartermijn in weken, article 6:7 Awb and article 69 Vw"

    def formula(persoon, period, parameters):
        algemeen = awb.bezwaartermijn_weken.formula(persoon, period, parameters)
        return where(persoon("besluit_onder_vreemdelingenwet", period), 4, algemeen)


class artikel_69(Reform):
    def apply(self):
        self.update_variable(bezwaartermijn_weken)


VARIABLES = [besluit_onder_vreemdelingenwet, minister_is_bevoegd]
REFORM = artikel_69
