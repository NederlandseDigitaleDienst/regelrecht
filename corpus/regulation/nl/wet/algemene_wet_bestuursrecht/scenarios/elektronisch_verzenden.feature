Feature: Elektronisch verzenden alleen aan wie dat kenbaar maakte
  Een bestuursorgaan verzendt een bericht alleen elektronisch aan een
  geadresseerde die uitdrukkelijk kenbaar heeft gemaakt langs die weg
  voldoende bereikbaar te zijn (Awb 2:8, sinds 1 januari 2026). Het
  uitvoeringsbeleid dat kiest langs welke weg een besluit wordt toegezonden,
  houdt zich eraan.

  Background:
    Given the calculation date is "2026-03-02"

  Scenario: Wie kenbaar maakte elektronisch bereikbaar te zijn, krijgt het bericht elektronisch
    Given the following parameters:
      | elektronisch_bereikbaar_kenbaar_gemaakt | true |
    When I evaluate outputs "elektronisch_verzenden_toegestaan" of "algemene_wet_bestuursrecht"
    Then the execution succeeds
    Then output "elektronisch_verzenden_toegestaan" is true

  Scenario: Wie het niet kenbaar maakte, krijgt het bericht niet elektronisch
    Given the following parameters:
      | elektronisch_bereikbaar_kenbaar_gemaakt | false |
    When I evaluate outputs "elektronisch_verzenden_toegestaan" of "algemene_wet_bestuursrecht"
    Then the execution succeeds
    Then output "elektronisch_verzenden_toegestaan" is false
