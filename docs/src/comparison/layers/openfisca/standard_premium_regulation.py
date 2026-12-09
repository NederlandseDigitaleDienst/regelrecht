"""Regeling standaardpremie 2025.

Article 1: the standaardpremie of article 4 of the Wet op de zorgtoeslag is
2,112 euro for 2025. In a country package this is a parameter file.
"""

PARAMETERS = {
    "healthcare_allowance": {
        "standard_premium": {
            "values": {"2025-01-01": 2112.00},
        },
    }
}
