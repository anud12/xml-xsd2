- Ecocide is the destruction of the environment by humans
- Ending that destroys the world
- Destroy all factions / Supreme ruler
- Timer for externals events
    - Planet goes kaboom in x turns
    - Planet is a living being and does something in x turns
    - Underground civilization arisen from the ground
- Progress bar for external faction/events to protect the planet
    - Convince external godlike faction to save the planet, ending the game (no need to play, you won)





# Flow
An idle game with a finite end.
A playthrough should be around 10 minutes.

Player entity is an investor
- He gains "value" per x turns
    - The income is only increasing forcing the player to use it
- It creates Records for X value, where each record have specific properties, and that grants them tags, at the moment they do not do anything
  - 


Exploration can "explore" regions similar to minesweeper.

The game needs conditions to end. To win the game you must have the highest score.
Each ending has a different scoring rules.
- Initial condition is interest, It starts at X and it must not breach 0
- At at specific times (time/ combination of tags that are in play) would trigger other advancements/actions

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



## Initial Flow
Start with just an inventory.
In it there is a single `outpost`(4 triple chevron `>>>` pointing to circle ) which would
- allow "discovering" of "points of interest"
- start with 3,
- progress bar for "discovering" others


### Points of interest
- Each point of interest can be surveyed and that will at tags
    - can find minerals
    - can find magic 