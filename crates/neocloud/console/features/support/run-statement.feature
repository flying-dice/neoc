@ignore
Feature: Run a statement on the SQL page (called by the SQL scenarios, never run on its own)

  Scenario: Run
    * clear(t('sql-statement'))
    * input(t('sql-statement'), statement)
    * click(t('sql-run'))
