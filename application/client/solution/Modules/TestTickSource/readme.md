# Ecocide 

## Gameplay
Top-down 2D, tile-based, real-time industrial strategy game focused on exploration, resource exploitation, logistical expansion and planetary destruction.
Single-player sandbox without combat or time pressure, designed around short, procedurally generated sessions.


### Flow

- Begin with a self-sufficient `Mobile Construction Vehicle (MCV)` at a random location.
    - The `MCV` can explore the surface and reveal exposed resources.
- Explore the surface and choose a permanent deployment site.
    - The primary resources are `Metals`, `Carbon` and `Gas`.
    - Resources are represented as `capacity` rather than accumulated quantities, determining what the economy can support.
    - The `MCV` permanently deploys into the initial industrial base, providing basic `Power`, construction capabilities and logistical coverage.
- Establish basic extraction, fuel production, power and manufacturing.
    - Construction consumes accumulated `Build Time`.
      - `Build time` is an `accumulated quantity` which is created by reserving `capacity`.
    - Insufficient `capacity` suspends dependent entities or functions.
    - Entities can be dismantled instantly and freely to release reserved `capacity`.
- Expand logistical coverage, develop local economies and manufacture specialized vehicles.
    - Connected logistical areas share an `economy`, while disconnected areas operate independently.
    - Vehicles reserve `Freight` capacity and use accumulated `Diesel` to increase movement speed.
- Survey geological properties and buried resources. Use demolition to expose useful deeper layers where necessary.
    - The planet consists of multiple procedurally generated `geological layers`.
    - Discovered geological information remains permanently available.
    - `Demolition` destroys occupying entities and exposes the next geological layer.
- Establish advanced manufacturing and develop remote industrial sites when appropriate.
    - `Remote construction` requires additional `Freight` capacity without connecting separate economies.
    - Vehicles and remotely constructed infrastructure remain structurally dependent on their `manufacturer`.
- Build `Fracturing Stations` to reach the planetary cracking threshold and approach the optimal fracturing range.
    - `Geological weakness` influences fracturing effectiveness.
    - Each planet has a predetermined optimal `fracturing range`.
    - Both insufficient and excessive fracturing are undesirable.
- Continue industrial development for a higher score or initiate `planetary cracking` to end the session.
    - `Score` is based on current gross primary resource generation and cracking quality.
    - There is no time limit or automatic defeat condition.


## Theme
Dieselpunk set in WW1 era of technology, where analog/mechanical technology is mass-produced,
and what now can be done with electricity, here its done by magic.
Everything is powered by majority of distilled oil (petrol/kerosine/diesel/fuel oil), rest is coal.
And other more efficient power sources aren't being investigated since it can be offset by magic use.

Magic users are rare, and magic as a commodity itself is uncommon.

### Available historical technology
#### Locomotion
- Tracked locomotion technology exists and could replace wheeled locomotion if needed, offering superior cross-country mobility
  at the cost of top speed, fuel efficiency and maintenance requirements.


#### Infantry
##### Weapons
- **Bolt-action rifles:** The standard infantry firearm. Reliable, mechanically simple, magazine-fed and capable of penetrating personal armour.
- **Submachine guns:** Exist since the late WW1 period. Fire pistol-calibre ammunition, offering automatic fire at the expense of penetration and effective range.
- **Machine guns:** Both heavy and light machine guns exist. Heavy variants are primarily crew-operated, while lighter variants offer greater mobility.
- **Pistols and revolvers:** Established sidearms, generally using pistol-calibre ammunition.
- **Shotguns:** Available, primarily using conventional low-velocity ammunition.
- **Grenades:** Both fragmentation and explosive grenades exist.
- **Artillery:** Conventional field artillery, mortars and heavy artillery are established technologies.
##### Armor
- Steel armour plates (used by tanks) are available, including personal armour, shields and vehicle armour.
- Personal armour can provide protection against pistol-calibre ammunition, but rifle-calibre ammunition remains a significant threat.
#### Aviation
- Anti-aircraft magic makes combat flight impractical
#### Spacefaring
- Steam-rocket propulsion: Petroleum-fired boilers heat water, producing high-pressure steam expelled through propulsion nozzles. Water serves as reaction mass, petroleum as the energy source.
- Interplanetary travel: Steam-powered spacecraft can travel between planets, but require substantial fuel and water reserves.
- Spacecraft construction: Large, mechanically complex vessels featuring boilers, pressure vessels, pumps, turbines and radiator assemblies.
- Space infrastructure: Orbital stations, refuelling depots and industrial facilities support interplanetary operations.
- Orbital access: Spacecraft cannot independently escape planetary gravity wells. Specialized teleportation magic transports vessels between planetary surfaces and orbital spaceports.


## Progression
```mermaid
flowchart LR
    RM[Raw Metals] --> EX[Extractor]
    RCAR[Raw Carbon] --> EX
    RG[Raw Gas] --> EX

    EX --> M[Metals]
    EX --> C[Carbon]
    EX --> G[Gas]

    C --> R[Refinery]
    R --> F[Fuel]

    F --> PS[Power Station]
    PS --> P[Power]

    F --> DP[Diesel Plant]
    DP --> D[Diesel]

    C --> CP[Chemical Plant]
    G --> CP
    CP --> E[Energetics]

    M --> FA[Factory]
    M --> MW[Motor Works]
    M --> EW[Engineering Works]

    P --> FA
    P --> MW
    P --> EW

    FA --> BT[Build Time]
    MW --> BT
    EW --> BT

    MW --> FR[Freight]

    FR --> V[Vehicles]
    D --> V

    EW --> RC[Remote Construction]
    FR --> RC

    E --> DC[Demolition Charge]
    DC --> GL[Deeper Geological Layers]
    GL --> RM
    GL --> RCAR
    GL --> RG

    E --> FS[Fracturing Station]
    P --> FS
    GW[Geological Weakness] --> FS

    FS --> FC[Fracturing Capacity]
    FC --> PC[Planetary Cracking]

%% Type definitions
    classDef infrastructure fill:#4472C4,stroke:#305496,color:#fff
    classDef capacity fill:#548235,stroke:#375623,color:#fff
    classDef accumulated fill:#BF9000,stroke:#806000,color:#fff
    classDef geology fill:#806040,stroke:#604020,color:#fff
    classDef activity fill:#777777,stroke:#555555,color:#fff
    classDef objective fill:#C0504D,stroke:#953735,color:#fff

%% Type assignments
    class EX,R,PS,DP,CP,FA,MW,EW,DC,FS,V infrastructure
    class M,C,G,F,P,E,FR,FC capacity
    class BT,D accumulated
    class RM,RCAR,RG,GL,GW geology
    class RC activity
    class PC objective
```

### World
- The planet is represented by a finite, wrapping, tile-based world.
- Each tile consists of multiple procedurally generated `geological layers`.
- Each layer has its own resource availability, geological weakness and terrain properties.
- All geological layers are generated at the beginning of the session.
- Deeper layers generally contain fewer resources but greater geological weakness.
- The final geological layer is permanently unusable and unnavigable.

### Exploration
- Exploration occurs automatically within an entity's exploration radius.
- Different entities have different exploration capabilities, ranging from exposed resources to buried geological properties.
- Discovered information remains permanently available.
- There is no `fog of war`, only unexplored territory and unknown geological information.
- Exposing a geological layer does not automatically reveal its properties.

### Resources
- Resources are divided into three categories:
    - `Raw resources` — naturally occurring geological deposits.
    - `Capacity` — continuous economic capabilities that can be generated and reserved.
    - `Accumulated quantities` — resources produced over time, stored and consumed when needed.
- Raw resources are extracted without depleting their geological deposits.
- Infrastructure can reserve existing capacities to generate other capacities or accumulated quantities.

### Economy
- Each `economy` maintains its own capacity supply and demand.
- Capacity reservations are divided into:
    - `Structural capacity` — supports the existence of an entity.
    - `Operational capacity` — supports the functionality of an entity.
- Insufficient structural capacity suspends the entire entity.
- Insufficient operational capacity suspends the dependent function.
- Capacity is evaluated collectively, without prioritizing individual entities.
- Capacity shortages can propagate throughout production chains.
- Circular production dependencies are permitted as long as all capacity requirements are satisfied.

### Logistics
- `Logistical coverage` determines both economic connectivity and construction coverage.
- Connected logistical areas share an economy, including indirectly connected areas.
- Disconnected logistical areas operate independently.
- Economies automatically merge or separate as logistical connectivity changes.
- Capacity cannot be shared between disconnected economies.

### Manufacturing
- Manufacturing capabilities determine which entities can be constructed and where.
- Manufacturers reserve capacity to generate accumulated `Build Time`.
- Build Time is stored individually by each manufacturer.
- The player manually selects the manufacturer responsible for construction.
- Construction is instantaneous and consumes accumulated Build Time.
- Previously accumulated Build Time can be spent even when its production is suspended.
- Construction is permitted even if it causes a capacity shortage.
- Stationary infrastructure occupies individual tiles and cannot be constructed on occupied tiles.

### Remote Construction
- Advanced manufacturing enables construction within disconnected logistical areas.
- `Remote construction` does not establish economic connectivity.
- Structural capacity is reserved from the manufacturer's economy.
- Operational capacity is reserved from the destination economy.
- Generated capacity contributes to the destination economy.
- Advanced construction reserves additional `Freight` capacity throughout the constructed entity's existence.

### Structural Dependencies
- Vehicles and remotely constructed infrastructure remain structurally dependent on their originating `manufacturer`.
- Their structural capacity reservations follow the manufacturer's current economy.
- Structural dependencies remain unchanged when economies merge or separate.
- Destroying or dismantling a manufacturer also destroys its structurally dependent entities.

### Dismantling
- Entities can be dismantled instantly and freely.
- Dismantling remains available regardless of economic conditions.
- Dismantling releases reserved capacities but does not refund spent Build Time.
- Dismantling does not alter the underlying geological layer.

### Movement
- Mobile entities move through navigable tiles using eight-directional movement without cutting corners.
- Movement speed is influenced by terrain.
- Mobile entities do not obstruct each other's movement.
- Movement destinations are manually assigned.
- Vehicles reserve `Freight` capacity throughout their existence.
- Accumulated `Diesel` increases movement speed but is not required for movement.
- Vehicles automatically replenish Diesel within logistical coverage.

### Deployment
- Certain vehicles can `deploy` into stationary infrastructure.
- Deployment can be permanent or reversible, depending on the vehicle.
- Deployment enables functions such as extraction, manufacturing and logistical coverage.
- Deployed vehicles retain their existing structural dependencies.

### Demolition
- Demolition charges are manually detonated and affect an irregular area with a known minimum and maximum radius.
- Demolition destroys occupying entities and advances affected tiles by one geological layer.
- Demolition charges can trigger other demolition charges, creating chain reactions.
- Overlapping detonations can advance tiles through multiple geological layers.
- Demolition provides access to buried resources and greater geological weakness at the expense of existing industrial potential.

### Fracturing
- Operational fracturing infrastructure contributes towards a shared planetary `Fracturing Capacity`, regardless of economic connectivity.
- Local `geological weakness` influences fracturing effectiveness.
- Each planet has a procedurally generated fracturing requirement and optimal fracturing range.
- Planetary cracking follows a `Goldilocks principle`:
    - Insufficient fracturing prevents planetary cracking.
    - Optimal fracturing maximizes cracking quality.
    - Excessive fracturing reduces cracking quality.
- Planetary cracking is manually initiated and instantaneous.

### Scoring
- Industrial score is based on current gross generation of primary resource capacities.
- Reserved capacities do not reduce the industrial score.
- Intermediate capacities and accumulated quantities do not directly contribute to the score.
- Cracking quality influences the final score.
- The player must balance industrial exploitation against geological destruction.

### Session
- Each session begins on a newly generated planet.
- Sessions are intended to last approximately 10 minutes, without an enforced time limit.
- There are no hostile entities or automatic defeat conditions.
- A session ends through successful planetary cracking or voluntary abandonment.
- There is no persistent progression between sessions other than player knowledge.
