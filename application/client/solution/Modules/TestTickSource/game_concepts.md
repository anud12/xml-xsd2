# Ecocide

## Flow
A real-time industrial strategy game with a finite ending.
A standard playthrough should take around 10 minutes, but the player can continue indefinitely.

- Each playthrough starts fresh, without meta-progression.
- The player starts with an MCV (Mobile Construction Vehicle).
    - Can move, deploy and pack up.
    - Deployment location matters.
- The player knows the objective from the beginning.
- Replayability comes from adapting to procedurally generated planetary conditions.
- Gameplay should resemble early RTS campaigns rather than competitive RTS matches.
- Ecocide is a consequence of industrial development, not the initial objective.
- The MVP has no hostile entities.

## World
- Each planet is procedurally generated using a seed.
- The planet is represented by a small, finite, wrapping 2D grid.
- Planet dimensions are known from the beginning.
- Unexplored terrain is not rendered, resulting in an irregular visible grid.
- Exploration can be performed through multiple mechanics.
- Discovering resources does not grant access to them.
- There are no underground maps or spatial layers.

## Entities
- The game state consists of a global collection of entities.
- The grid is a visualization of entities returned by a query.
- Entities have tags consisting of named numerical values.
    - Tags can be assigned or computed.
- Entities can contain subentities, each having distinct properties and functionality.
- Functionality is determined by tags and actions.

### Actions
- An action requires an entity to perform it.
- Actions can be commanded by the player or performed autonomously.
- Actions can:
    - Reserve or provide capacity.
    - Consume or produce accumulated resources.
    - Transfer resources between subentities.
    - Modify entities and tags.
    - Establish economic connections.
    - Transform terrain.
    - Trigger events.
- Actions do not necessarily require resources.
- Action initiation is a UI responsibility.
- Action execution and operational requirements are simulation responsibilities.

## Economy
There are two types of resources:
- Capacity resources.
- Accumulated resources.

### Capacity resources
- Planetary resources provide capacity rather than accumulated quantities.
- Capacity determines whether a functionality is enabled, not its performance.
- Capacity is reserved by actions rather than by ownership of entities.
    - Owning a vehicle does not require movement-related capacity.
    - Moving the vehicle reserves capacity.
    - Stopping releases the allocation.
- An action can reserve capacity while producing another capacity or an accumulated resource.
- Production rates are determined by entity properties.
    - Reserving 1 oil capacity can enable diesel production at an entity-defined rate.
    - More advanced machinery can produce more diesel using the same capacity.

#### Capacity shortages
- If demand exceeds available capacity, all actions requiring that capacity within the economy are suspended.
- Suspended actions retain their demand.
- Actions resume when their requirements are satisfied.
- There is no priority-based allocation or proportional efficiency reduction.
- Loss of capacity can cascade through dependent actions and resources.

### Accumulated resources
- Accumulated resources are stored on individual entities or subentities.
- Entities have individual storage limits.
- Resources are produced and consumed through actions.
- An action can consume a resource only if the performing entity has it locally available.
- An economy containing a resource does not imply that every entity has that resource available for immediate consumption.

### Local economies
- Multiple independent economies can exist simultaneously.
- An economy consists of economically connected entities.
- An individual entity can constitute an independent economy.
- Capacity supply and demand are pooled across the economy.
- Accumulated resources remain stored on individual entities.
- Economic failures are contained within the affected economy unless dependencies extend beyond it.

#### Economic connections
- Economic connections are a gameplay mechanic.
- Connections are universal and are not restricted to specific resources.
- Entities can have an area of influence.
    - An entity within another entity's influence becomes economically connected.
    - Only one entity needs to provide influence.
    - The resulting connection is mutual.
- Connections are transitive.
- Economies merge and separate as connections are established or lost.
- Other mechanics can establish connections independently of physical proximity.
- Influence respects the wrapping topology of the planet.

#### Resource exchange
- Resource exchange occurs automatically between eligible subentities belonging to the same economy.
- Resources do not need to pass through intermediate entities.
- Exchange occurs at a finite rate.
- Exchange throughput is additive across eligible exchange partners.
    - An entity exchanging at 2 units/s with one partner can potentially exchange at 4 units/s with two partners.
- Exchange is limited by available stock, storage and applicable exchange rates.
- When economies separate, entities retain their stored resources.
- There are no conveyor belts, physical hauling or resource routing.

##### Providers and consumers
- Resource exchange behaviour is defined through tags.
- A subentity can be a provider or consumer of a specific resource, but cannot be both simultaneously.
- A parent entity can provide and consume the same resource through separate subentities.
- Consumer resources cannot be drained by other consumers.

Example:
- A vehicle has two diesel tanks.
    - Internal tank: consumer, contains 20 diesel.
    - Supply tank: provider, contains 20 diesel.
- Another vehicle connected to its economy can receive up to 20 diesel from the supply tank.
- The internal tank remains reserved for the vehicle's own use.

##### Internal transfers
- Actions can transfer resources between subentities of the same entity.
- Internal transfers can replenish provider storage from consumer storage.
- Transfers occur at defined rates.
- Transfers can be passive or capacity-dependent.
- Internal transfers follow the same action system as industrial production.

## Industry
- Planetary capacity must be brought under the player's control before it can be used.
- Resource access should be represented through industrial entities and their functionality rather than abstract territorial claims.
- The player develops industry through construction, specialized machinery and improvements.
- Locality matters when establishing economic connections and accessing planetary resources.
- Locality does not determine resource routing within an economy.

### Stationary and mobile machinery
- Stationary machinery provides industrial functionality at a fixed location.
- Specialized vehicles can perform exploration and industrial actions autonomously.
- Ordinary vehicle functionality should not require repetitive deployment and undeployment.
- Autonomous vehicles can operate as independent economies using intrinsic capacity and stored resources.
- Connecting to another economy allows vehicles to replenish their supplies.
- Replenishment takes time, providing a sense of maintenance without manual inventory management.

### Technology
- Technological progression is implicit.
- Advanced machinery becomes accessible through industrial capabilities and production requirements.
- There is no explicit research grind.
- Advanced machinery can be strictly superior to older machinery.
- Older machinery does not need to retain an artificial gameplay niche.

#### Technology tiers
- Technology tiers define the technological and mechanical scope of a scenario.
- A playthrough can begin at a more developed technological stage.
- Lower tiers can be used to limit complexity for new players.
- Higher tiers can introduce new machinery, resources, actions, actors and gameplay mechanics.
- Technology tiers are not persistent player progression.

## Planetary exploitation
- Initial industrial development focuses on surface resources.
- Horizontal expansion is limited by the finite size of the planet.
- Further expansion becomes possible through deeper planetary exploitation.
- Deeper exploitation should provide increasingly profitable opportunities.

### Excavation
- Going deeper is represented by destroying or transforming portions of the existing surface.
- Excavation can remove existing planetary capacities and reveal new ones.
- Excavated terrain remains traversable but has a high movement cost.
- Industrial activity visibly transforms the planet within the existing 2D view.
- Ecological destruction does not require a separate pollution or environmental responsibility system.

## Score
- Score is a numerical resource visible throughout the session.
- Score is tied exclusively to capacity-based industrial functionality.
    - Functionality that consumes capacity contributes to the score.
    - Functionality that generates capacity contributes to the score.
    - Structure improvements can increase their contribution through improved functionality.
- Accumulated resource production does not directly generate score.
- Score should be bounded by the finite industrial potential of the planet.
- Leaving the game running indefinitely should not continuously increase score.
- Scores are associated with the planetary seed and scenario configuration.
- Scores do not provide advantages in subsequent playthroughs.

## Events
- Events represent significant developments within a session.
- Events can introduce additional opportunities, mechanics or entities.
- Events can be terminal or non-terminal.
- The player can pursue additional objectives before completing a terminal event.

### Planet cracking
- Planetary core extraction is the primary objective of the MVP.
- The process is inspired by Deep Core Mining from Elite Dangerous.
- Preparation for planetary cracking should itself be profitable.
- As surface opportunities become exhausted, deeper exploitation becomes the natural continuation of industrial development.
- The final operation cracks the planet and terminates the session.
- Evacuation is not required as a gameplay action.
- The ending is a consequence of an industrial operation rather than an abstract victory command.
- Players can continue developing the planet before completing the final operation.

### Failure
- The game should have a definitive failure condition.
- Temporary economic collapse does not necessarily constitute defeat.
- The exact terminal failure condition is not yet defined.

### Session pressure
- There is no enforced time limit.
- There is no hostility in the MVP.
- There is no passive deterioration intended to force session completion.
- Increasing profitability through deeper exploitation provides the incentive to progress towards the ending.
- The player can win or continue developing the planet to achieve a better result.

## Future mechanics

### Allied autonomous operators
- A guild or space outpost could enable the arrival of additional autonomous operators.
- This represents the planet becoming accessible to non-specialized explorers.
- Operators behave similarly to other players belonging to the same side.
- They can independently explore, construct industry and participate in economies.
- Their decisions can benefit or interfere with the player's operations.
- They may consume resources that the player intended to use elsewhere.
- This introduces PvE-like interactions without requiring hostile entities.

## Open design questions
- Planet dimensions and generation rules.
- Exploration mechanics.
- MCV deployment requirements.
- Movement and terrain costs.
- Resource access requirements.
- Capacity and accumulated resource types.
- Production and consumption recipes.
- Exchange behaviour when supply is insufficient.
- Exchange limits between entities with different rates.
- Evaluation of circular capacity dependencies.
- Construction and improvement mechanics.
- Excavation requirements and terrain transformations.
- Scoring formula and score capture at session termination.
- Planet cracking requirements.
- Terminal failure condition.