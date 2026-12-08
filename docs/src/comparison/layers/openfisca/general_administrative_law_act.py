"""Algemene wet bestuursrecht, article 6:7.

The period for an objection or an appeal is six weeks.
"""

from numpy import full
from openfisca_core.periods import DateUnit
from openfisca_core.variables import Variable

from stelsel import Person


class objection_weeks(Variable):
    value_type = int
    entity = Person
    definition_period = DateUnit.YEAR
    label = "Objection period in weeks, article 6:7"

    def formula(person, period, parameters):
        return full(person.count, 6)


VARIABLES = [objection_weeks]
