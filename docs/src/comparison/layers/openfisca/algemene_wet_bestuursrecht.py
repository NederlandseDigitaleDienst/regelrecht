"""Algemene wet bestuursrecht, article 6:7.

The period for an objection or an appeal is six weeks.
"""

from numpy import full
from openfisca_core.periods import DateUnit
from openfisca_core.variables import Variable

from stelsel import Persoon


class bezwaartermijn_weken(Variable):
    value_type = int
    entity = Persoon
    definition_period = DateUnit.YEAR
    label = "Bezwaartermijn in weken, article 6:7"

    def formula(persoon, period, parameters):
        return full(persoon.count, 6)


VARIABLES = [bezwaartermijn_weken]
