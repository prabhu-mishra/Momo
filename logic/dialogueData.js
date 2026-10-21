.pragma library

var lines = ({
    dragHold: [
        "Mujhe uthaya kyun? Koi kaam-dhaam nahi hai kya?",
        "Arre aaram se! Main fragile software hoon. 🥹",
        "Achha, ab main tera cursor-controlled employee hoon?",
        "Neeche rakh de bhai, meri shift khatam ho gayi.",
        "Mouse pakda hai toh khud ko pro gamer samajh raha hai?"
    ],
    shake: [
        "BHAI, KYA GALTI KAR DI MAINE?! 💀",
        "Windows bhi itna hang nahi hota jitna tu mujhe hila raha hai!",
        "Mere andar ka processor resignation de raha hai. 😭",
        "Bhai, mujhe shake karne se extra features unlock nahi honge!",
        "Ek second… meri soul abhi loading mein hai.",
        "Aise hi apni productivity bhi hila ke on kar le. 💀",
        "RUK JA, MAIN TERA SCREENSHOT LE LUNGI!"
    ],
    upwardRelease: [
        "Bhai, mujhe NASA bhejne ka budget hai tere paas?",
        "Main gayi toh wapas kaun tere bugs dekhega? 😭",
        "Gravity ne toh personal dushmani nikaal li!",
        "OYE! Landing ki permission toh le leti!",
        "Mujhe laga promotion mila, ye toh free fall nikla. 💀",
        "Bhai, parachute optional tha ya bhool gaya?",
        "Itni upar kyun? Teri expectations toh pehle hi high hain!",
        "Safe landing! Ab tu apna pending kaam bhi land karwa de."
    ],
    ambient: [
        "Bhai, screen ko ghoorne se kaam complete nahi hota. 😭",
        "Itne tabs khol rakhe hain, padh kya raha hai—poori internet?",
        "Main toh pixel hoon, phir bhi tujhse zyada active hoon.",
        "Developer sahab, mujhe banate-banate apna kaam toh mat bhool jaana! 💀",
        "Aaj keyboard use bhi karega ya bas mujhe ghoomega?",
        "Bhai, kuch nahi chahiye. Bas thoda attention lene aayi thi. 👉👈",
        "Psst… haan tu hi. Ek baar meri taraf dekh na. ✨",
        "Aaj main bahut productive hoon. Abhi tak 0 bugs banaye!",
        "Mujhe pata hai tu busy hai… bas disturb karne aayi thi. Hehe.",
        "Bhai, mere paas gossip nahi hai. Tere browser tabs kaafi hain.",
        "Ek virtual headpat mil jaata toh din ban jaata. 🥹",
        "Main chup thi toh iska matlab ye nahi ki main so rahi thi!",
        "Tu kaam kar, main yahan professional supervision kar rahi hoon.",
        "Aaj ka vibe: tu coding kar, main cute lagungi.",
        "Bhai, mujhe update mat karna bhoolna. Main emotionally attached hoon apne features se. 💚",
        "Bhai, tera TODO list toh meri family tree se bhi lamba hai.",
        "Code likhne aaya tha ya indentation se ladne?",
        "Compile hone se pehle hi tu celebration mode mein chala gaya.",
        "Ek bug fix kiya aur teen naye dost bana liye. Wah!",
        "Bhai, Ctrl+S daba de. Bhagwan bharose development mat kar.",
        "Tere project ka naam Final hai, Final2 hai, ya Final_REAL_FINAL?",
        "Itni der se screen pe hai, compiler ko bhi awkward lag raha hoga.",
        "Bhai, error message padh le. Woh tujhse baat karne ki koshish kar raha hai.",
        "Main desktop pe roam kar rahi hoon, tu ideas mein hi roam kar raha hai.",
        "Commit message: 'fixed stuff' — wah, kya documentation hai! 💀"
    ],
    welcomeBack: [
        "Ohooo, wapas aa gaya! Desktop ab phir interesting hoga.",
        "Kahan gaya tha bhai? Main yahan wallpaper se baatein kar rahi thi.",
        "Finally! Mujhe laga tu mujhe GitHub pe chhod ke bhaag gaya.",
        "Welcome back, developer sahab. Bugs ne tumhari attendance laga di hai.",
        "Aa gaya mera favourite human… ab thoda kaam bhi kar le. 😌",
        "Main yahin thi. Haan, thodi dramatic hoon. Toh kya hua?",
        "Itni der! Main toh apne imaginary vacation se bhi wapas aa gayi."
    ],
    taskPraise: [
        "Look at you go! One more thing handled. ♡",
        "A little task, a big win. I'm proud of you! ✨",
        "Task complete! You earned a cozy break. 🌸"
    ],
    dailyGreeting: [
        "Ohooo, wapas aa gaya! Desktop ab phir interesting hoga.",
        "Welcome back, developer sahab. Aaj bhi ek chhota win karte hain? ✨",
        "Aa gaya mera favourite human… chalo aaj ka din cozy banate hain. 😌"
    ],
    focusNudge: [
        "A tiny task at a time, okay? I’m cheering for you. 🌸",
        "Want to pick one little task and make it today's win? ♡",
        "Your list is waiting patiently. We can start with just one. ✨"
    ],
    timerComplete: [
        "Focus session complete! Take a cozy little breath. ♡",
        "You stayed with it—lovely work. Stretch or sip some water? 🌸",
        "That timer is done. You earned a gentle pause. ✨"
    ],
    dailySummary: [
        "Here’s your little check-in for today. ♡",
        "A gentle recap of today's progress, just for you. 🌸"
    ],
    memoryCallback: [
        "I found a little moment we saved together. ♡",
        "This memory still makes me smile. 🌸",
        "Look what we tucked away in our little journal. ✨"
    ]
})

function linesFor(category) {
    return lines[category] || []
}
