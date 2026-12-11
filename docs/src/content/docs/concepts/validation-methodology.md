---
title: "RegelRecht Validation: From Analysis-First to Execution-First"
description: "The argument behind RegelRecht's execution-first validation method, how it relates to Wetsanalyse, and what the expert's role becomes when a language model writes the first draft."
---

## Problem statement

Turning law into working software is hard. For fifteen years, teams have worked in silos on methods, frameworks, and languages for formalizing legal rules. Scalability is a challenge. 

This document traces those fifteen years and sets out a validation method that fits the way RegelRecht works. The procedure as it runs today is summarized on [Execution-First Validation](./methodology); this page is the argument behind it.

## Existing methods

### Wetsanalyse

Wetsanalyse is a legal analysis method developed in the practice of Dutch Tax Administration. The method is codified in the book *Wetsanalyse* (Ausems, Bulles & Lokin, 2021). Further development is taken up in the context of the implementation of rules as code in Dutch administration.

The core of Wetsanalyse is the **Juridisch Analyseschema (JAS)**: a classification system of 13 element types that labels every formulation in legislation, from legal subject and legal relationship to derivation rule, variables and parameters. 

The process has six steps:

```mermaid
flowchart TD
    A[Legal text] --> B[1. Determine scope]
    B --> C[2. Make structure visible\nAnnotate with JAS labels]
    C --> D[3. Pin down meaning\nDefine terms + create examples]
    D --> E[4. Validate\nWalk through scenarios with multidisciplinary team]
    E -->|Errors found| C
    E --> F[5. Flag missing policy\nReport undocumented choices]
    F --> G[6. Build knowledge model\nData model, rule model, process model]
    G --> H[Specification for IT system]
```

It has three characteristics:

1. **People do everything**: annotation, definition, modeling, and validation are all human work
2. **Validation checks your own work**: the multidisciplinary team reviews models it built itself
3. **Traceability is built in**: every element in the knowledge model points back to the source text in the law

The output is a knowledge model consisting of a data model (FBM/ER), rule model (DMN decision tables) and process model (BPMN). This model is the basis for building an IT system.

### Common ground across existing methodst
[Mariette: er wordt maar één methode beschreven, als je onderstaande kenmerken wil noemen en iets zeggen over common ground, dan zou je iig. Flint moeten noemen (al heeft dat niet alle onderstaande karakteristieken]

Despite differences in terminology, existing methods follow the same pattern:

1. **Decomposition**: break the legal text into manageable units
2. **Identification**: recognize key concepts (who, what, when, what consequence)
3. **Interpretation**: explicitly record what the law means
4. **Modeling**: organize into data, rule, and process models
5. **Validation**: test against concrete scenarios and test cases
6. **Traceability**: trace every rule back to the source

All these methods are *analysis-first*: they start from the law and work toward a model or rule set. The translation is done entirely by people.

## The RegelRecht ecosystem

RegelRecht is a broad execution ecosystem for making laws machine-executable, wider in scope than a method or a DSL. Three principles set it apart from the analysis-first tradition.

### Execution-first

Where existing methods share an analysis-first approach, RegelRecht aims to create a coherent system of machine-executable legislation. Laws interact across boundaries and citizens are not burdened with complexity.

The rulework gets *single source of truth* status for how the law works. It is not an analysis layer that leads to a translation. The output of the analysis **is** the law in executable form.

### Transparent and simple

The execution-first starting point requires transparency: open source, and understandable to experts from different disciplines when they need to reach a joint decision on how laws work.

The core of the schema consists of simple logical operators that people can verify. No vendor lock-in, no convoluted stack of schemas.

### Scalable analysis

Existing methods laid the groundwork for dealing with the legal reality of machine-executability. That process is interdisciplinary and intensive.

Within the RegelRecht ecosystem, generative AI is the starting point: AI generates candidate ruleworks, and the analysis (or validation) runs against those candidates. This creates potential for faster and broader coverage.

## The expert's changing role

AI changes the role of the legal expert:

```mermaid
flowchart LR
    subgraph Analysis-first
        direction TB
        W1[Expert builds\ninterpretation] --> W2[Expert validates\nown work]
    end

    subgraph Execution-first
        direction TB
        R1[AI generates\nproposal] --> R2[Expert challenges\nproposal]
    end

    Analysis-first -.->|shift| Execution-first
```

| | Analysis-first | Execution-first |
|---|---|---|
| Who creates? | Human | AI |
| Who validates? | Same team | Legal expert |
| Cognitive task | Build + check | Challenge + judge |
| Traceability | Built in at creation | Checked after the fact |
| Interpretation choices | Explicitly documented | Implicit in AI output |
| Scale | Limited by human capacity | Limited by validation capacity |

The bottleneck moves from *creation* to *validation*.

### Risks of the shift

The shift introduces specific risks that do not exist in analysis-first:

- **Automation bias**: the tendency to accept AI output as correct
- **Anchoring**: the AI's proposal influences the expert's judgment
- **Blind spots**: the AI does not know what it does not know; neither does a reviewer who is not actively searching
- **Implicit interpretation choices**: where the law is ambiguous, the AI makes a choice without documenting it

## Where legal validation fits

When this page was first written, the automated pipeline ended at reverse validation, and the step after it was a gap: nobody had a structured way to judge the AI's proposal as a lawyer would. The desk checks have since closed part of that gap.

```mermaid
flowchart TD
    A[Legal text in YAML] --> B[MvT research\nExtract parliamentary examples]
    B --> C[AI generates machine_readable]
    C --> D[Schema validation + BDD tests\nmax 3 iterations]
    D --> E[Reverse validation\nTraceability check]
    E --> F[Letter-fidelity audit\nConcept hygiene]
    F --> G{Judgement question?}
    G -->|No| H[Rulework]
    G -->|Yes| W[Expert workshop]
    W --> C
```

The automated and desk steps cover:
- **Structural correctness**: schema validation
- **Behavioral correctness**: BDD tests based on MvT examples
- **Traceability**: reverse validation checks whether every element points to the legal text
- **Fidelity to the letter**: an audit per lid that separates what the text says from what the toelichting explains
- **Conceptual soundness**: a check that a value bound across two laws means the same thing in both

What remains for the expert is judgement: where the law allows more than one reading, where practice decides, where the text is defective. That differs from the Wetsanalyse validation step (step 4), because:

1. The expert did not build the proposal; the mental model is absent
2. The AI does not document its interpretation choices; they must be uncovered
3. The scale demands an efficient process; not every law can take weeks

## Validation method in four phases

```mermaid
flowchart TD
    subgraph A ["Phase A: Generate (automated)"]
        A1[MvT research] --> A2[AI drafts a rulework]
        A2 --> A3[Schema + BDD iteration loop]
        A3 --> A4[Reverse validation]
    end

    A4 --> CANDIDATE["Candidate rulework\n+ traceability report\n+ BDD results\n+ list of assumptions"]

    CANDIDATE --> B

    subgraph B ["Phase B: Expert preparation"]
        B1[B1. Completeness check\nAll articles covered?\nAnything wrongly skipped?]
        B2[B2. Assumption assessment\nFlagged assumptions\njustifiable or incorrect?]
        B3[B3. Interpretation inventory\nWhere does the law\nallow multiple readings?\nWhich did the AI pick?]
        B1 --> B2 --> B3
    end

    B3 --> C

    subgraph C ["Phase C: Scenario validation (workshop)"]
        C1[C1. Walk through MvT scenarios if present\nDo outcomes match\nlegislative intent?]
        C2["C2. Expert builds\nadversarial scenarios\n— Edge cases from practice\n— Unless-paths\n— Boundary values\n— Concurrence"]
        C3[C3. Run adversarial scenarios\non the engine]
        C1 --> C2 --> C3
    end

    C3 --> PASS{Approved?}
    PASS -->|No| ITERATE[Iterate:\nadjust the rulework\nback to A or B]
    ITERATE --> A2
    PASS -->|Yes| D

    subgraph D ["Phase D: Wrap-up"]
        D1[D1. Policy gaps noted]
        D2[D2. Assumptions accepted]
        D3[D3. Expert sign-off]
    end

    D3 --> DONE[Validated rulework]
```

### Phase A: Generate (automated, in use)

This is the current pipeline, run by hand through the `law-interpret` skill or at scale by the enrich worker. The AI generates a candidate rulework and automated checks filter structural errors and untraceable elements. The output is a *proposal with documentation*:

- **Traceability report**: which elements are grounded in the legal text, which are assumptions
- **BDD results**: which MvT scenarios pass and fail
- **List of assumptions**: elements that do not follow directly from the text but are needed for execution

### Phase B: Expert preparation

The expert reviews the proposal *before* scenarios are run. It draws on insights from Wetsanalyse. The desk skills now prepare most of the material for it: the corpus review reports coverage (B1), reverse validation lists the assumptions (B2), and the letter-fidelity audit lists the places where the letter and the toelichting part ways (B3). The judgement on each item is still the expert's.

**B1. Completeness check**: Are all articles covered? Did the AI skip articles that contain executable logic? This is analogous to the scope step (step 1) of Wetsanalyse, asked after the fact: has everything been analyzed?
[Mariette: hoe weet je wat 'compleet' is? Dat vereist dat vooraf duidelijk is wat het werkgebied voor de uit te voeren taak is. Hoe bepaalt RR dat, en wordt dat vastgelegd? Bv. in de Participatiewet zitten verschillende voorzieningen (algemene bijstand, bijzondere bijstand, inkomenstoeslag etc.) met verschillende specs]

**B2. Assumption assessment**: Reverse validation has flagged assumptions. The expert assesses each one: is this a defensible choice, or does it need to change? This addresses the risk of implicit interpretation choices.

**B3. Interpretation inventory**: Where does the law allow multiple readings? Which reading did the AI pick? Is it defensible? This is analogous to the meaning step (step 3) of Wetsanalyse, asked in reverse: is the AI's reading correct? This step counters automation bias.

### Phase C: Scenario validation (workshop)

The expert validates the *behavior* of the rulework, not the YAML itself.

**C1. Walk through MvT scenarios**: The engine runs scenarios from parliamentary documents. The expert checks whether the outcomes follow from the law as enacted, and where they differ from the example, which of the two is right.

**C2. Build additional scenarios**: This is where the expert is irreplaceable. The AI has no access to case law, implementation practice, or political context. The expert builds scenarios that stress-test the rulework:
- Edge cases from practice and case law
- Exception paths ("unless" clauses)
- Boundary values (just above/below thresholds)
- Concurrence situations (interaction between laws)

**C3. Run additional scenarios**: The engine runs them. The expert checks the outcomes. Errors lead to iteration.

### Phase D: Wrap-up

Analogous to the policy-gap step (step 5) of Wetsanalyse:

- **Policy gaps** are noted, where the law underspecifies and a choice was made
- **Assumptions** are formally accepted or rejected
- **Expert sign-off** is recorded

## Design principles of the method

### The expert does not read YAML

The expert reviews *reports* and *outcomes*, not the rulework itself. The automated pipeline delivers:
- A traceability report in readable form
- Scenario outcomes with references to articles in the law
- A list of assumptions and interpretation choices with references to the relevant concepts in the law

### The expert challenges the proposal

The difference with Wetsanalyse validation matters: the expert did not build the proposal and must actively search for errors. The method structures that search by asking for adversarial scenarios. [Mariette: mi. gebeurt dat in WA ook; praktijkvoorbeelden of scenario's dienen om de classificatie en interpretatie (vastgelegde betekenis) te challengen]

### The letter leads, the MvT tests

The first version of this method treated worked examples from the Memorie van Toelichting as ground truth: when the engine disagreed with an example, the rulework was wrong. Practice showed that rule to be too strong. An MvT explains the bill as introduced, and Cabinet and Parliament can amend it; in the Wet op de zorgtoeslag the original memorandum works out an example in which an insured person with an uninsured partner receives no allowance at all, an outcome a nota van wijziging rejected and replaced with the rule in the law today. An example is therefore a test to be checked against the enacted text, not a norm. When the two disagree, the text decides, and the disagreement itself is a finding worth recording.
[Mariette: ik denk dat de TK deze uitkomst niet ok vond (en dat opmerkte in het Verslag) en dat het kabinet dit daarom in de NvW aanpaste; nog checken in de parlementaire geschiedenis] 

### The method is iterative

```mermaid
flowchart LR
    V0[Hypothetical\nvalidation process] --> E0[Expert\nconsultation]
    E0 --> V1[Validation process v1]
    V1 --> W1[Workshop 1\nExecute + evaluate]
    W1 --> V2[Validation process v2]
    V2 --> W2[Workshop 2\nExecute + evaluate]
    W2 --> VN[Validation process vN]
    VN --> PUB[Publication]
```

The method itself is developed via a Design Science Research approach:
1. Design a hypothetical validation process based on insights from Wetsanalyse and Human-GenAI interaction
2. Present it to experts from the legal domain
3. Run the process in workshops with real cases
4. Evaluate and iterate
5. Publish findings

## Comparison with Wetsanalyse

| Wetsanalyse step | RegelRecht equivalent | Difference |
|---|---|---|
| 1. Determine scope | Phase A: select law | Same |
| 2. Structure annotation (JAS) | AI generates machine_readable | Human → AI |
| 3. Pin down meaning | B3: Interpretation inventory | Proactive → reactive |
| 4. Validate with scenarios | C1–C3: Scenario validation | Own work → someone else's proposal |
| 5. Flag policy gaps | D1: Note policy gaps | Same |
| 6. Build knowledge model | Phase A: machine_readable YAML | Human → AI |

The method keeps the discipline of Wetsanalyse (traceability, scenarios, policy gaps) but adapts the execution to the reality that the expert *judges* rather than *builds*.

## Status

The generate, check and desk steps are in use; the skills that carry them are listed on [Execution-First Validation](./methodology). The expert phases are designed and have their tooling (`regelrecht-audit-products` for a validation session, `regelrecht-uitvoeringstoets` for a session with implementation practice), but the repository records no validating workshop yet. What it does record is a legal expert's written review of three RFCs ([RFC-002](/rfcs/rfc-002), [RFC-008](/rfcs/rfc-008) and [RFC-009](/rfcs/rfc-009)), whose eleven corrections seed the curated legal memo in [RFC-027](/rfcs/rfc-027), and a session with OCW and DUO around one proof of concept. The Design Science Research loop above has not yet reached its workshops, and there are no findings to publish.
