# Outage of the booking service, 14 May

At 09:12 a deployment raised the number of workers from 8 to 32. Each worker holds 5 database connections. The database allows 100. From 09:14 new bookings failed with "too many clients"; reading existing bookings went on working, because the read replica has a limit of its own.

The alert for failed bookings fired at 09:31, 17 minutes after the first failure, since it only looks at the average of 15 minutes. Tomas was on call and rolled the deployment back at 09:40. Bookings worked again at 09:43.

412 bookings failed. The people affected were not told by us; support answered 23 tickets. We have since set a limit of 16 workers in the deployment check. The alert has not been changed yet.
