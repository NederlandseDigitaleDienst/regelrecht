"""Vreemdelingenwet 2000, articles 14 and 69.

Article 14: the minister decides on an application for a residence permit.
Article 69: in deviation from article 6:7 of the Algemene wet bestuursrecht,
the period for an objection or an appeal is four weeks.
"""

from numpy import full, where
from openfisca_core.periods import DateUnit
from openfisca_core.reforms import Reform
from openfisca_core.variables import Variable

import general_administrative_law_act as general_act
from stelsel import Person


class decision_under_aliens_act(Variable):
    value_type = bool
    entity = Person
    definition_period = DateUnit.YEAR
    label = "The decision for this person is one under the Vreemdelingenwet 2000"


class minister_is_competent(Variable):
    value_type = bool
    entity = Person
    definition_period = DateUnit.YEAR
    label = "Article 14"

    def formula(person, period, parameters):
        return full(person.count, True)


class objection_weeks(general_act.objection_weeks):
    label = "Objection period in weeks, article 6:7 and article 69"

    def formula(person, period, parameters):
        general = general_act.objection_weeks.formula(person, period, parameters)
        return where(person("decision_under_aliens_act", period), 4, general)


class article_69(Reform):
    def apply(self):
        self.update_variable(objection_weeks)


VARIABLES = [decision_under_aliens_act, minister_is_competent]
REFORM = article_69
