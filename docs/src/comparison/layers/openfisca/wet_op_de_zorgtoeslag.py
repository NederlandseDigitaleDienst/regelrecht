"""Wet op de zorgtoeslag, articles 2 and 4, for a single person.

Article 2: an insured person whose normpremie is lower than the
standaardpremie is entitled to the difference. Article 4 leaves the
standaardpremie to the minister, so this module reads that parameter and
does not hold it.
"""

from openfisca_core.periods import DateUnit
from openfisca_core.variables import Variable

from stelsel import Persoon

PARAMETERS = {
    "zorgtoeslag": {
        "drempelinkomen": {"values": {"2025-01-01": 28200.96}},
        "percentage_drempelinkomen_alleenstaande": {"values": {"2025-01-01": 0.01896}},
        "percentage_toetsingsinkomen": {"values": {"2025-01-01": 0.137}},
    }
}


class toetsingsinkomen(Variable):
    value_type = float
    entity = Persoon
    definition_period = DateUnit.YEAR
    label = "Toetsingsinkomen"


class hoogte_zorgtoeslag(Variable):
    value_type = float
    entity = Persoon
    definition_period = DateUnit.YEAR
    label = "Zorgtoeslag, article 2"

    def formula(persoon, period, parameters):
        p = parameters(period).zorgtoeslag
        inkomen = persoon("toetsingsinkomen", period)
        boven_drempel = (inkomen - p.drempelinkomen).clip(min=0)
        normpremie = (
            p.percentage_drempelinkomen_alleenstaande * p.drempelinkomen
            + p.percentage_toetsingsinkomen * boven_drempel
        )
        return (p.standaardpremie - normpremie).clip(min=0)


VARIABLES = [toetsingsinkomen, hoogte_zorgtoeslag]
